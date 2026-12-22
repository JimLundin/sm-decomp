use super::Rules;

#[test]
fn each_rule_table_names_every_member_of_its_enum_once() {
    let rules = Rules::default();
    for (member, row) in rules.families {
        assert_eq!(row.member, member);
    }
    for (member, row) in rules.marked_nothing {
        assert_eq!(row.member, member);
    }
}
