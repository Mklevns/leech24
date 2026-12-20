#[path = "../examples/review_vectors.rs"]
mod generator;

#[test]
fn frozen_research_outputs() {
    assert_eq!(
        generator::vectors(),
        include_str!("vectors/research.txt").replace("\r\n", "\n")
    );
}
