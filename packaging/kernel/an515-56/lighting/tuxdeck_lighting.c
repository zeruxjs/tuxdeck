// SPDX-License-Identifier: GPL-2.0-only
// Temporary diagnostic. No WMI methods or direct controller access.
#include <linux/acpi.h>
#include <linux/module.h>
#include "reference.h"

#include "snapshot.h"

static int read_state(char *buf, const struct kernel_param *kp)
{
	u8 a[ARRAY_SIZE(fields)], b[ARRAY_SIZE(fields)];
	int err;
	unsigned int i, len = 0;

	if (!ec)
		return -ENODEV;
	err = snapshot(a);
	if (err)
		return err;
	err = snapshot(b);
	if (err)
		return err;
	if (memcmp(a, b, sizeof(a)))
		return -EAGAIN;
	for (i = 0; i < ARRAY_SIZE(fields); i++)
		len += sysfs_emit_at(buf, len, "%s=%u\n", fields[i], a[i]);
	return len;
}

static const struct kernel_param_ops state_ops = { .get = read_state };
module_param_cb(state, &state_ops, NULL, 0444);

static int __init lighting_init(void)
{
	if (!reference_machine() ||
	    ACPI_FAILURE(acpi_get_handle(NULL, "\\_SB.PC00.LPCB.EC0", &ec)))
		return -ENODEV;
	return 0;
}

static void __exit lighting_exit(void)
{
}

module_init(lighting_init);
module_exit(lighting_exit);
MODULE_LICENSE("GPL");
MODULE_DESCRIPTION("AN515-56 read-only lighting diagnostics");
