/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef TUXDECK_FAN_GUARD_H
#define TUXDECK_FAN_GUARD_H

#include <linux/mutex.h>
#include <linux/workqueue.h>

/*
 * Internal driver contract, never a userspace ABI. An owner must hold the
 * exclusive device reference through quiesce and teardown. Callbacks run
 * under lock, may sleep and must not re-enter the guard.
 */
struct td_guard_ops {
	/* Validate the exact enrolled profile, both channels, thermal margin,
	 * conflicts, AC and ownership. No writes. Reject missing evidence.
	 */
	int (*check)(void *device);
	/* Restore one channel, then confirm automatic mode by readback. */
	int (*restore)(void *device, unsigned int channel);
};

struct td_guard {
	struct mutex lock;
	struct delayed_work timer;
	const struct td_guard_ops *ops;
	void *device;
	unsigned long deadline;
	u64 epoch;
	bool armed;
	bool recovering;
	bool blocked;
};

int td_guard_init(struct td_guard *guard, const struct td_guard_ops *ops,
		  void *device);
int td_guard_acquire(struct td_guard *guard, u64 *epoch);
/* The callback is driver-internal and must validate a typed request against
 * the enrolled channels and duty limits under the guard lock.
 */
int td_guard_change(struct td_guard *guard, u64 epoch,
                    int (*apply)(void *device, const void *plan), const void *plan);
int td_guard_renew(struct td_guard *guard, u64 epoch);
int td_guard_stop(struct td_guard *guard, u64 epoch);
int td_guard_quiesce(struct td_guard *guard);
int td_guard_resume(struct td_guard *guard);

#endif
