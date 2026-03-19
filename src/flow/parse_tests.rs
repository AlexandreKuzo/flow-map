//! Minimal tests for flow parsing (no external files).

#[cfg(test)]
mod tests {
    use crate::flow::parse_flow_xml;

    const MINIMAL_FLOW: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Flow xmlns="http://soap.sforce.com/2006/04/metadata">
    <label>Test Flow</label>
    <processType>Flow</processType>
    <start>
        <connector><targetReference>A</targetReference></connector>
    </start>
    <actionCalls>
        <name>A</name>
        <label>Action A</label>
        <actionName>SomeAction</actionName>
        <actionType>apex</actionType>
        <connector><targetReference>B</targetReference></connector>
    </actionCalls>
    <recordLookups>
        <name>B</name>
        <label>Get Record</label>
        <object>Account</object>
        <connector></connector>
    </recordLookups>
</Flow>"#;

    #[test]
    fn parse_minimal_flow() {
        let parsed = parse_flow_xml(MINIMAL_FLOW).unwrap();
        assert_eq!(parsed.label, "Test Flow");
        assert_eq!(parsed.process_type, "Flow");
        assert_eq!(parsed.graph.start.as_deref(), Some("A"));
        assert!(parsed.graph.nodes.contains_key("A"));
        assert!(parsed.graph.nodes.contains_key("B"));
        let path = crate::flow::graph::execution_path(&parsed.graph);
        assert!(path.len() >= 2);
        assert_eq!(path[0].node_name, "A");
        assert_eq!(path[1].node_name, "B");
    }
}
