// SPDX-License-Identifier: GPL-2.0-only
// Optional Linux 7.0 hwmon adapter for one audited Acer firmware.
// No automatic module alias, EC I/O, arbitrary method calls, or write handlers.
#include <linux/dmi.h>
#include <linux/hwmon.h>
#include <linux/module.h>
#include <linux/pci.h>
#include <linux/slab.h>
#include <linux/wmi.h>
#include <linux/unaligned.h>

#define NITRO_GUID "7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56"
#define SYS_INFO 5
#define FAN_MODE_STATUS 15
#define FAN_DUTY_STATUS 17
#define KEYBOARD_STATUS 21

static DEFINE_MUTEX(query_lock);

struct nitro {
	struct wmi_device *wdev;

};

static bool reference_machine(void)
{
	return dmi_match(DMI_SYS_VENDOR, "Acer") &&
		dmi_match(DMI_PRODUCT_NAME, "Nitro AN515-56") &&
		dmi_match(DMI_BOARD_NAME, "Scala_TLM") &&
		dmi_match(DMI_BOARD_VERSION, "V1.10") &&
		dmi_match(DMI_BIOS_VERSION, "V1.10") &&
		dmi_match(DMI_BIOS_DATE, "03/28/2024") &&
		dmi_match(DMI_EC_FIRMWARE_RELEASE, "1.7") &&
		pci_dev_present((const struct pci_device_id[]) {
			{ PCI_DEVICE(0x8086, 0x9a49) }, { }
		}) &&
		pci_dev_present((const struct pci_device_id[]) {
			{ PCI_DEVICE(0x10de, 0x1f9d) }, { }
		});
}

/* Firmware WMBH 5: status, little-endian sensor reading, capability bits.
 * WMBH 21 returns the global lighting state without selecting a zone.
 */
static int query(struct nitro *n, u8 method, u8 sensor, u8 reply[static 16])
{
	u8 payload[8] = {};
	struct wmi_buffer in = { .length = sizeof(payload), .data = payload };
	struct wmi_buffer out = {};
	size_t size = method == KEYBOARD_STATUS ? 16 : 8;
	int err;

	/* Linux acer-wmi uses different selectors for behavior and duty. */
	switch (method) {
	case SYS_INFO:
		if (sensor && sensor != 1 && sensor != 2 && sensor != 6 && sensor != 10)
			return -EINVAL;
		payload[0] = !!sensor;
		payload[1] = sensor;
		break;
	case KEYBOARD_STATUS:
		if (sensor)
			return -EINVAL;
		break;
	case FAN_MODE_STATUS:
	case FAN_DUTY_STATUS:
		if (sensor > 1)
			return -EINVAL;
		in.length = 4;
		payload[0] = sensor ? (method == FAN_MODE_STATUS ? 8 : 4) : 1;
		break;
	default:
		return -EOPNOTSUPP;
	}
	mutex_lock(&query_lock);
	err = wmidev_invoke_method(n->wdev, 0, method, &in, &out);
	if (!err) {
		if (out.length != size || !out.data || *(u8 *)out.data)
			err = -EIO;
		else
			memcpy(reply, out.data, size);
		kfree(out.data);
	}
	mutex_unlock(&query_lock);
	return err;
}

static int fan_read(struct device *dev, enum hwmon_sensor_types type,
		    u32 attr, int channel, long *value)
{
	struct nitro *n = dev_get_drvdata(dev);
	u8 reply[16];
	int err;

	if (channel < 0 || channel > 1)
		return -EOPNOTSUPP;
	if (type == hwmon_temp && attr == hwmon_temp_input) {
		u16 degrees;

		err = query(n, SYS_INFO, channel ? 10 : 1, reply);
		if (err)
			return err;
		degrees = get_unaligned_le16(reply + 1);
		if (!degrees || degrees > 125)
			return -ENODATA;
		*value = degrees * 1000;
		return 0;
	}
	if (type == hwmon_pwm && attr == hwmon_pwm_enable) {
		err = query(n, FAN_MODE_STATUS, channel, reply);
		if (err)
			return err;
		switch ((reply[1] >> (channel ? 6 : 0)) & 3) {
		case 1: *value = 2; break; /* automatic */
		case 2: *value = 0; break; /* full */
		case 3: *value = 1; break; /* manual */
		default: return -ENODATA;
		}
		return 0;
	}
	if (type == hwmon_pwm && attr == hwmon_pwm_input) {
		err = query(n, FAN_DUTY_STATUS, channel, reply);
		if (err)
			return err;
		if (reply[1] > 100)
			return -ENODATA;
		*value = DIV_ROUND_CLOSEST(reply[1] * 255, 100);
		return 0;
	}
	if (type != hwmon_fan || attr != hwmon_fan_input)
		return -EOPNOTSUPP;
	err = query(n, SYS_INFO, channel ? 6 : 2, reply);
	if (err)
		return err;
	*value = get_unaligned_le16(reply + 1);
	return *value == U16_MAX ? -ENODATA : 0;
}

static int fan_label(struct device *dev, enum hwmon_sensor_types type,
		     u32 attr, int channel, const char **value)
{
	if (channel < 0 || channel > 1 ||
	    !((type == hwmon_fan && attr == hwmon_fan_label) ||
	      (type == hwmon_temp && attr == hwmon_temp_label)))
		return -EOPNOTSUPP;
	*value = channel ? "GPU" : "CPU";
	return 0;
}

static ssize_t keyboard_level_show(struct device *dev,
				   struct device_attribute *attr, char *buf)
{
	struct nitro *n = dev_get_drvdata(dev);
	u8 reply[16];
	int err = query(n, KEYBOARD_STATUS, 0, reply);

	if (err)
		return err;
	if (reply[3] > 100)
		return -ENODATA;
	return sysfs_emit(buf, "%u\n", reply[3]);
}
static DEVICE_ATTR_RO(keyboard_level);
static struct attribute *nitro_attrs[] = { &dev_attr_keyboard_level.attr, NULL };
ATTRIBUTE_GROUPS(nitro);

static const struct hwmon_ops ops = {
	.visible = 0444,
	.read = fan_read,
	.read_string = fan_label,
};

static const struct hwmon_channel_info * const channels[] = {
	HWMON_CHANNEL_INFO(temp, HWMON_T_INPUT | HWMON_T_LABEL,
				HWMON_T_INPUT | HWMON_T_LABEL),
	HWMON_CHANNEL_INFO(pwm, HWMON_PWM_ENABLE | HWMON_PWM_INPUT,
				HWMON_PWM_ENABLE | HWMON_PWM_INPUT),
	HWMON_CHANNEL_INFO(fan, HWMON_F_INPUT | HWMON_F_LABEL,
				HWMON_F_INPUT | HWMON_F_LABEL),
	NULL
};
static const struct hwmon_chip_info chip = { .ops = &ops, .info = channels };

/* Different WMI objects reuse method numbers. Never use the BH command
 * set on AA or BE. These callbacks are attached only to their own device.
 */
static int peripheral_read(struct device *dev, bool battery, u64 selector, u64 *value)
{
	__le64 data = cpu_to_le64(selector);
	const struct wmi_buffer input = { .length = battery ? 4 : 8, .data = &data };
	struct wmi_buffer output = {};
	int err;

	mutex_lock(&query_lock);
	err = wmidev_invoke_method(to_wmi_device(dev), 0, battery ? 20 : 2, &input, &output);
	if (!err) {
		if (!output.data || output.length != 8)
			err = -EIO;
		else
			*value = get_unaligned_le64(output.data);
		kfree(output.data);
	}
	mutex_unlock(&query_lock);
	return err;
}

static ssize_t charge_limit_show(struct device *dev, struct device_attribute *attr, char *buf)
{
	u64 value;
	int err = peripheral_read(dev, true, 0x101, &value);

	if (err)
		return err;
	if (!(value & BIT(0)) || (value & 0xffff00) || ((value >> 24) & 0xff) > 1)
		return -ENODATA;
	return sysfs_emit(buf, "%u\n", (unsigned int)((value >> 24) & 1));
}
static DEVICE_ATTR_RO(charge_limit);
static struct attribute *battery_attrs[] = { &dev_attr_charge_limit.attr, NULL };
ATTRIBUTE_GROUPS(battery);

static ssize_t keyboard_timeout_show(struct device *dev, struct device_attribute *attr, char *buf)
{
	u64 value;
	int err = peripheral_read(dev, false, 0x88401, &value);

	if (err)
		return err;
	if (value != 0x80000 && value != 0x1e0000080000ULL)
		return -ENODATA;
	return sysfs_emit(buf, "%u\n", value == 0x80000 ? 0 : 30);
}
static DEVICE_ATTR_RO(keyboard_timeout);

static ssize_t usb_cutoff_show(struct device *dev, struct device_attribute *attr, char *buf)
{
	u64 value;
	int err = peripheral_read(dev, false, 4, &value);
	unsigned int cutoff;

	if (err)
		return err;
	switch (value) {
	case 663296: cutoff = 0; break;
	case 659200: cutoff = 10; break;
	case 1314560: cutoff = 20; break;
	case 1969920: cutoff = 30; break;
	default: return -ENODATA;
	}
	return sysfs_emit(buf, "%u\n", cutoff);
}
static DEVICE_ATTR_RO(usb_cutoff);
static struct attribute *settings_attrs[] = {
	&dev_attr_keyboard_timeout.attr, &dev_attr_usb_cutoff.attr, NULL
};
ATTRIBUTE_GROUPS(settings);

static int probe(struct wmi_device *wdev, const void *context)
{
	struct device *hwmon;
	struct nitro *n;
	u8 reply[16];
	int err;

	if (!reference_machine() || wmidev_instance_count(wdev) != 1)
		return -ENODEV;
	if (context == battery_groups)
		return devm_device_add_group(&wdev->dev, battery_groups[0]);
	if (context == settings_groups)
		return devm_device_add_group(&wdev->dev, settings_groups[0]);
	n = devm_kzalloc(&wdev->dev, sizeof(*n), GFP_KERNEL);
	if (!n)
		return -ENOMEM;
	n->wdev = wdev;
	err = query(n, SYS_INFO, 0, reply);
	if (err)
		return err;
	if ((get_unaligned_le16(reply + 3) & 0x223) != 0x223)
		return -ENODEV;
	hwmon = devm_hwmon_device_register_with_info(&wdev->dev,
			"tuxdeck_nitro", n, &chip, nitro_groups);
	return PTR_ERR_OR_ZERO(hwmon);
}

static const struct wmi_device_id ids[] = {
	{ NITRO_GUID, NULL },
	{ "79772EC5-04B1-4BFD-843C-61E7F77B6CC9", battery_groups },
	{ "61EF69EA-865C-4BC3-A502-A0DEBA0CB531", settings_groups },
	{}
};
static struct wmi_driver nitro_driver = {
	.driver.name = "tuxdeck_nitro",
	.id_table = ids,
	.probe = probe,
	.no_singleton = true,
};
module_wmi_driver(nitro_driver);
MODULE_LICENSE("GPL");
MODULE_DESCRIPTION("TuxDeck AN515-56 read-only WMI sensors");
