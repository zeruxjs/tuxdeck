/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef TD_FAN_WMI_H
#define TD_FAN_WMI_H
#include "fan_guard.h"
struct wmi_device;

/* Private driver state. Never accept limits or device pointers from IPC.
 * No enrolled profile currently exists. Only duty-first profiles qualify.
 */
struct td_fans {
	struct td_guard guard;
	struct wmi_device *wdev;
	u8 minimum[2];
	bool duty_first_verified;
};

enum td_mode { TD_AUTO = 1, TD_MAX = 2, TD_MANUAL = 3 };
struct td_target {
	enum td_mode mode;
	u8 percent;
};

int td_fans_change(struct td_fans *fans, u64 epoch,
		   const struct td_target targets[2]);
int td_fans_restore(void *device, unsigned int channel);
#endif
