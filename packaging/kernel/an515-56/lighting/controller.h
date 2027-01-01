// SPDX-License-Identifier: GPL-2.0-only
// Opt-in replacement sensor build only. No writes on probe, resume or unload.
#include <linux/acpi.h>
#include <linux/hex.h>
#include "snapshot.h"

static bool lighting_fault;
#ifndef TD_RGB
static const u8 red_recovery[19] = {
	[2] = 100, [4] = 255, [7] = 255, [10] = 255, [13] = 255, [16] = 255
};

#endif

/* This driver is an explicit replacement on the physically checked unit.
 * The normal sensor module has no lighting endpoint.
 * Firmware field order: mode, speed, level, direction, accent, four RGBs.
 */
static int lighting_call(struct wmi_device *dev, u32 method, u8 *data, size_t size)
{
	struct wmi_buffer in = { .length = size, .data = data }, out = {};
	int err = wmidev_invoke_method(dev, 0, method, &in, &out);

	if (err)
		return err;
	if (!out.data || (out.length != 8 && (method != 20 || out.length != 4)) || *(u8 *)out.data)
		err = -EIO;
	kfree(out.data);
	return err;
}

static int lighting_effect(struct wmi_device *dev, const u8 *plan, u8 kles)
{
	u8 payload[16] = { plan[0], plan[1], plan[2], plan[0] == 3 ? 8 : 0,
			   plan[3], plan[4], plan[5], plan[6], kles, 1 };
	return lighting_call(dev, 20, payload, sizeof(payload));
}

#ifndef TD_RGB
static int lighting_write(struct wmi_device *dev, const u8 *plan, u8 kles)
{
	int i, err;

	for (i = 3; i >= 0; i--) {
		u8 bytes[4] = { BIT(i) };

		memcpy(&bytes[1], &plan[7 + i * 3], 3);
		err = lighting_call(dev, 6, bytes, sizeof(bytes));
		if (err)
			return err;
	}
	return lighting_effect(dev, plan, kles);
}

#endif

static int lighting_snapshot(u8 *plan)
{
	u8 values[ARRAY_SIZE(fields)];
	int err = snapshot(values);

	if (err)
		return err;
	/* Never activate PSEE or change selector or KLES through this path. */
	if (values[0] != 1 || values[1] != 1 || values[6] != 0)
		return -EOPNOTSUPP;
	memcpy(plan, values + 2, 4);
	memcpy(plan + 4, values + 7, 15);
	if (plan[0] > 5 || plan[1] > 9 || plan[2] > 100 || plan[3] > 2)
		return -ERANGE;
	return 0;
}

static int lighting_compare(const u8 *expected)
{
	u8 actual[19];
	int err = lighting_snapshot(actual);

	return err ? err : (memcmp(expected, actual, sizeof(actual)) ? -ESTALE : 0);
}

static ssize_t keyboard_lighting_show(struct device *dev, struct device_attribute *attr,
				      char *buf)
{
	u8 plan[19];
	int err;

	mutex_lock(&query_lock);
	err = lighting_fault ? -EIO : lighting_snapshot(plan);
	mutex_unlock(&query_lock);
	if (err)
		return err;
	return sysfs_emit(buf, "%*phN\n", 19, plan);
}

#ifdef TD_RGB
static bool effect_allowed(const u8 *plan)
{
	static const u8 profiles[][7] = {
		{1, 4, 100, 1, 255, 0, 255},
		{1, 2, 100, 1, 255, 0, 255},
		{1, 8, 100, 1, 255, 0, 255},
		{3, 5, 100, 1, 50, 255, 50},
		{2, 4, 100, 1, 50, 255, 50},
		{4, 4, 100, 1, 0, 30, 255},
		{5, 4, 100, 1, 0, 255, 0},
	};
	unsigned int i;

	for (i = 0; i < ARRAY_SIZE(profiles); i++)
		if (!memcmp(profiles[i], plan, sizeof(profiles[i])))
			return true;
	return false;
}

static ssize_t keyboard_effects_show(struct device *dev, struct device_attribute *attr,
				     char *buf)
{
	return sysfs_emit(buf, "breathing wave neon shifting zoom breathing-speed\n");
}
static DEVICE_ATTR_RO(keyboard_effects);
#endif

static ssize_t keyboard_lighting_store(struct device *dev, struct device_attribute *attr,
				       const char *buf, size_t count)
{
#ifdef TD_RGB
	int (*const write_plan)(struct wmi_device *, const u8 *, u8) = lighting_effect;
#else
	const u8 dark[19] = { [2] = 100 };
	int (*const write_plan)(struct wmi_device *, const u8 *, u8) = lighting_write;
#endif
	u8 old[19], plan[19];
	int err;

	if (count != 76 || hex2bin(old, buf, 19) || hex2bin(plan, buf + 38, 19))
		return -EINVAL;
	if (!reference_machine())
		return -EPERM;
#ifdef TD_RGB
	if (!effect_allowed(plan) || !effect_allowed(old) || memcmp(old + 7, plan + 7, 12))
		return -EOPNOTSUPP;
#else
	if (memcmp(old, dark, 19) || memcmp(plan, red_recovery, 19))
		return -EOPNOTSUPP;
#endif
	mutex_lock(&query_lock);
	err = lighting_fault ? -EIO : lighting_compare(old);
	if (!err) {
		err = write_plan(to_wmi_device(dev), plan, 0);
		if (!err)
			err = lighting_compare(plan);
		if (err && (write_plan(to_wmi_device(dev), old, 0) ||
			    lighting_compare(old))) {
			lighting_fault = true;
			err = -EUCLEAN;
		}
	}
	mutex_unlock(&query_lock);
	return err ? err : count;
}
static DEVICE_ATTR_RW(keyboard_lighting);
static struct attribute *lighting_attrs[] = {
	&dev_attr_keyboard_lighting.attr,
#ifdef TD_RGB
	&dev_attr_keyboard_effects.attr,
#endif
	NULL
};
ATTRIBUTE_GROUPS(lighting);
