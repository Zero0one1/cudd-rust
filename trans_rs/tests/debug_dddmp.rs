use cudd::{DdManager, dddmp};

#[test]
fn debug_save_simple() {
    let path = "/tmp/debug_simple.bdd";

    // Create a simple BDD: x AND y
    let mut mgr = DdManager::new();
    let x = mgr.bdd_new_var().unwrap();
    let y = mgr.bdd_new_var().unwrap();
    let f = mgr.bdd_and(x, y).unwrap();

    println!("x = {:?}", x);
    println!("y = {:?}", y);
    println!("f = {:?}", f);

    // Save to file
    dddmp::save_bdd_text(&mgr, f, path).unwrap();

    // Print the file contents
    let contents = std::fs::read_to_string(path).unwrap();
    println!("File contents:\n{}", contents);
}
