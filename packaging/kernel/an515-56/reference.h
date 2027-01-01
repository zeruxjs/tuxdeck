// SPDX-License-Identifier: GPL-2.0-only
#include <linux/dmi.h>
#include <linux/pci.h>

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
