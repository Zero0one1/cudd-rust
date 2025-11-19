//! Test to verify NodeRef size optimization.

use cudd::cudd::node::NodeRef;

#[test]
fn test_noderef_size() {
    // NodeRef should be 4 bytes (packed u32)
    assert_eq!(std::mem::size_of::<NodeRef>(), 4);

    // Verify it still works correctly
    let node = NodeRef::regular(cudd::cudd::node::NodeId::new(42));
    assert_eq!(node.id().get(), 42);
    assert!(!node.is_complemented());

    let comp = node.complement();
    assert_eq!(comp.id().get(), 42);
    assert!(comp.is_complemented());
}
