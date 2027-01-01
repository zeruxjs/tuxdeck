// SPDX-License-Identifier: GPL-2.0-only
// Build-only guard. No WMI writer, module entry point or enrolled machine.
#include <linux/errno.h>
#include <linux/jiffies.h>
#include "fan_guard.h"

/* Scheduling bounds for review, not a hardware safety calibration. */
#define TD_CHECK_MS 250
#define TD_LEASE_MS 1500

static void td_schedule(struct td_guard *g)
{
	lockdep_assert_held(&g->lock);
	mod_delayed_work(system_highpri_wq, &g->timer,
			 msecs_to_jiffies(TD_CHECK_MS));
}

static int td_restore(struct td_guard *g)
{
	int cpu, gpu;

	lockdep_assert_held(&g->lock);
	g->recovering = true;
	cpu = g->ops->restore(g->device, 0);
	gpu = g->ops->restore(g->device, 1);
	if (cpu || gpu) {
		/* Never let a stale heartbeat cancel an incomplete recovery. */
		td_schedule(g);
		return cpu ? cpu : gpu;
	}
	g->armed = false;
	g->recovering = false;
	return 0;
}

static int td_health(struct td_guard *g)
{
	int ret;

	lockdep_assert_held(&g->lock);
	if (g->blocked || g->recovering || time_after_eq(jiffies, g->deadline))
		return -ETIME;
	ret = g->ops->check(g->device);
	if (ret)
		return ret;
	/* Include time spent waiting for the firmware. */
	return time_after_eq(jiffies, g->deadline) ? -ETIME : 0;
}

static void td_watch(struct work_struct *work)
{
	struct td_guard *g = container_of(to_delayed_work(work),
					  struct td_guard, timer);

	mutex_lock(&g->lock);
	if (g->armed) {
		if (td_health(g))
			td_restore(g);
		else
			td_schedule(g);
	}
	mutex_unlock(&g->lock);
}

int td_guard_init(struct td_guard *g, const struct td_guard_ops *ops, void *device)
{
	if (!g || !ops || !ops->check || !ops->restore || !device)
		return -EINVAL;
	*g = (struct td_guard){ .ops = ops, .device = device };
	mutex_init(&g->lock);
	INIT_DELAYED_WORK(&g->timer, td_watch);
	return 0;
}

int td_guard_acquire(struct td_guard *g, u64 *epoch)
{
	int ret = -EBUSY;

	if (!epoch)
		return -EINVAL;
	mutex_lock(&g->lock);
	if (g->blocked || g->armed || g->epoch == U64_MAX)
		goto out;
	ret = g->ops->check(g->device);
	if (ret)
		goto out;
	*epoch = ++g->epoch;
	g->armed = true;
	g->deadline = jiffies + msecs_to_jiffies(TD_LEASE_MS);
	td_schedule(g);
out:
	mutex_unlock(&g->lock);
	return ret;
}

/* Serialize the final safety check, transition, and readback against
 * independent expiry. A failed command may already have changed hardware.
 */
int td_guard_change(struct td_guard *g, u64 epoch,
                    int (*apply)(void *device, const void *plan), const void *plan)
{
	int ret = -ESTALE;

	if (!apply || !plan)
		return -EINVAL;
	mutex_lock(&g->lock);
	if (g->armed && g->epoch == epoch) {
		ret = td_health(g);
		if (!ret)
			ret = apply(g->device, plan);
		if (!ret)
			ret = td_health(g);
		if (ret && td_restore(g))
			ret = -EIO;
	}
	mutex_unlock(&g->lock);
	return ret;
}

int td_guard_renew(struct td_guard *g, u64 epoch)
{
	int ret = -ESTALE;

	mutex_lock(&g->lock);
	if (g->armed && g->epoch == epoch) {
		ret = td_health(g);
		if (ret)
			td_restore(g);
		else
			g->deadline = jiffies + msecs_to_jiffies(TD_LEASE_MS);
		/* A rapid series of renewals cannot postpone safety checks. */
	}
	mutex_unlock(&g->lock);
	return ret;
}

int td_guard_stop(struct td_guard *g, u64 epoch)
{
	int ret = -ESTALE;

	mutex_lock(&g->lock);
	if (g->armed && g->epoch == epoch)
		ret = td_restore(g);
	mutex_unlock(&g->lock);
	return ret;
}

/* Serialize lifecycle calls. On error retain device and callback ownership,
 * keep retrying and veto suspend. Never free a guard with pending work.
 */
int td_guard_quiesce(struct td_guard *g)
{
	int ret = 0;

	mutex_lock(&g->lock);
	g->blocked = true;
	if (g->armed)
		ret = td_restore(g);
	mutex_unlock(&g->lock);
	if (!ret)
		cancel_delayed_work_sync(&g->timer);
	return ret;
}

int td_guard_resume(struct td_guard *g)
{
	int ret = -EBUSY;

	mutex_lock(&g->lock);
	if (!g->armed && g->blocked) {
		ret = g->ops->check(g->device);
		if (!ret)
			g->blocked = false;
	}
	mutex_unlock(&g->lock);
	return ret;
}
