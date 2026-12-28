#[test]
fn escaped_contact_components_survive_import() {
    let address = r"Suite 2; East, C:\Office";
    let data = format!("BEGIN:VCARD\nVERSION:3.0\nN:Li\\;Chen;Ming;;;\nADR:;;{};;;;\nEND:VCARD", vesc(address));
    let cards = parse_vcf(data.lines().map(str::to_string).collect());
    assert_eq!(cards[0].f[F_ADDRESS], address);
    assert_eq!(cards[0].f[F_NAME], "Ming Li;Chen");
}
#[test]
fn quoted_label_does_not_become_the_contact_address() {
    let data = "BEGIN:VCARD\nVERSION:4.0\nFN:Li\nitem1.ADR;LABEL=\"Home: Beijing; CN\":;;Street 1;Beijing;;;CN\nitem2.TEL;TYPE=cell;VALUE=uri:tel:+1234\nEND:VCARD";
    let cards = parse_vcf(data.lines().map(str::to_string).collect());
    assert_eq!(cards[0].f[F_ADDRESS], "Street 1 Beijing CN");
    assert_eq!(cards[0].f[F_PHONE], "+1234");
}
