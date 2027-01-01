// SPDX-License-Identifier: GPL-2.0-only
static acpi_handle ec;
static const char *const fields[] = {
	"PSEE", "KBBA", "KBLE", "KBLS", "KBBP", "KBED", "KLES",
	"KBCR", "KBCG", "KBCB",
	"KB1R", "KB1G", "KB1B", "KB2R", "KB2G", "KB2B",
	"KB3R", "KB3G", "KB3B", "KB4R", "KB4G", "KB4B"
};

static int snapshot(u8 *values)
{
	unsigned int i;

	for (i = 0; i < ARRAY_SIZE(fields); i++) {
		unsigned long long value;
		acpi_handle handle;
		acpi_object_type type;

		if (ACPI_FAILURE(acpi_get_handle(ec, (char *)fields[i], &handle)) ||
		    ACPI_FAILURE(acpi_get_type(handle, &type)) ||
		    (type != ACPI_TYPE_FIELD_UNIT && type != ACPI_TYPE_LOCAL_REGION_FIELD))
			return -ENODEV;
		if (ACPI_FAILURE(acpi_evaluate_integer(handle, NULL, NULL, &value)) ||
		    value > 255)
			return -EIO;
		values[i] = value;
	}
	return 0;
}
