// SPDX-License-Identifier: GPL-2.0-only
// Review object only. No registration, user interface or device enrollment.
#include <linux/wmi.h>
#include <linux/slab.h>
#include <linux/unaligned.h>
#include "fan_wmi.h"

enum td_method { SET_MODE = 14, GET_MODE, SET_DUTY, GET_DUTY };

static int transfer(struct td_fans *f, enum td_method method, u64 value, u64 *reply)
{
	__le64 payload = cpu_to_le64(value);
	struct wmi_buffer in = {
		.data = &payload,
		.length = method == GET_MODE || method == GET_DUTY ? 4 : 8,
	};
	struct wmi_buffer out = {};
	int err;

	lockdep_assert_held(&f->guard.lock);
	err = wmidev_invoke_method(f->wdev, 0, method, &in, &out);
	if (err)
		return err;
	if (!out.data || out.length != 8 || *(u8 *)out.data)
		err = -EIO;
	else if (reply)
		*reply = get_unaligned_le64(out.data);
	kfree(out.data);
	return err;
}

static int verify_target(struct td_fans *f, unsigned int ch, struct td_target target)
{
	unsigned int shift = ch ? 6 : 0;
	u64 bitmap = ch ? 8 : 1;
	u64 id = ch ? 4 : 1;
	u64 result;
	int err, pass;

	for (pass = 0; pass < 2; pass++) {
		err = transfer(f, GET_MODE, bitmap, &result);
		if (err || ((result >> (8 + shift)) & 3) != target.mode)
			return err ?: -EIO;
		if (!pass && target.mode == TD_MANUAL) {
			err = transfer(f, GET_DUTY, id, &result);
			if (err || (u8)(result >> 8) != target.percent)
				return err ?: -EIO;
		}
	}
	return 0;
}

static int transition(struct td_fans *f, unsigned int ch, struct td_target target)
{
	unsigned int shift = ch ? 6 : 0;
	u64 bitmap = ch ? 8 : 1;
	u64 id = ch ? 4 : 1;
	int err;

	if (target.mode == TD_MANUAL) {
		err = transfer(f, SET_DUTY, id | ((u64)target.percent << 8), NULL);
		if (err)
			return err;
	}
	err = transfer(f, SET_MODE, bitmap | ((u64)target.mode << (16 + shift)), NULL);
	if (err)
		return err;
	return verify_target(f, ch, target);
}

int td_fans_restore(void *device, unsigned int channel)
{
	if (channel > 1)
		return -EINVAL;
	return transition(device, channel, (struct td_target){ .mode = TD_AUTO });
}

static int validate_pair(const struct td_fans *f, const struct td_target *targets)
{
	int ch;

	for (ch = 0; ch < 2; ch++) {
		struct td_target t = targets[ch];

		if (t.mode == TD_MANUAL) {
			if (!f->duty_first_verified || !f->minimum[ch] ||
			    t.percent < f->minimum[ch] || t.percent > 100)
				return -ERANGE;
		} else if ((t.mode != TD_AUTO && t.mode != TD_MAX) || t.percent) {
			return -EINVAL;
		}
	}
	return 0;
}

static int apply_pair(void *device, const void *plan)
{
	const struct td_target *targets = plan;
	struct td_fans *f = device;
	int ch, err;

	for (ch = 0; ch < 2; ch++) {
		if (time_after_eq(jiffies, f->guard.deadline))
			return -ETIME;
		err = transition(f, ch, targets[ch]);
		if (err)
			return err;
	}
	/* The second transition must preserve the first channel. */
	return verify_target(f, 0, targets[0]);
}

int td_fans_change(struct td_fans *f, u64 epoch, const struct td_target targets[2])
{
	struct td_target snapshot[2];
	int err;

	if (!targets || !f || !f->wdev || f->guard.device != f || !f->guard.ops ||
	    f->guard.ops->restore != td_fans_restore)
		return -ENODEV;
	/* Profile limits are immutable over the lifetime of a guard. */
	memcpy(snapshot, targets, sizeof(snapshot));
	err = validate_pair(f, snapshot);
	if (err)
		return err;
	return td_guard_change(&f->guard, epoch, apply_pair, snapshot);
}
