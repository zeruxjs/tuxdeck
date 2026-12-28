use tuxdeck_hardware::{Access, Capability, Feature, Identity, Mock, Snapshot, Verification};
#[test]
fn simulation_cannot_claim_observation() {
    let mock = Mock(Snapshot {
        identity: Identity {
            brand: Some("Acer".into()),
            product: Some("Nitro AN515-56".into()),
            ..Identity::default()
        },
        capabilities: vec![Capability {
            feature: Feature::Temperature,
            access: Access::ReadOnly,
            verification: Verification::Observed,
            detail: "fixture".into(),
        }],
        ..Snapshot::default()
    });
    let report = tuxdeck_core::inspect(&mock);
    assert!(report.details.contains(&("Model", "AN515-56".into())));
    assert!(
        report
            .details
            .contains(&("OEM controls", "Unverified".into()))
    );
    assert_eq!(
        report.snapshot.capabilities[0].verification,
        Verification::Simulated
    );
}
