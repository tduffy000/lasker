use lasker::{make_move, unmake_move, GameState, Move};

const CASES: &str = include_str!("make_unmake_cases.txt");

fn line(path: &[Move]) -> String {
    path.iter()
        .map(Move::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn walk(state: &mut GameState, depth: u8, path: &mut Vec<Move>) -> u64 {
    if depth == 0 {
        return 0;
    }

    // All siblings must restore the same parent, including its undo history.
    let parent = state.clone();
    let mut pairs = 0;
    for mv in state.position.legal_moves() {
        path.push(mv);
        make_move(mv, state).unwrap_or_else(|err| panic!("make {} failed: {:?}", line(path), err));
        pairs += walk(state, depth - 1, path);
        unmake_move(mv, state)
            .unwrap_or_else(|err| panic!("undo {} failed: {:?}", line(path), err));
        assert_eq!(*state, parent, "state changed after undoing {}", line(path));
        pairs += 1;
        path.pop();
    }
    pairs
}

fn check_positions(depth: u8) {
    let mut checked = 0;
    for (index, row) in CASES.lines().enumerate() {
        let row = row.split('#').next().unwrap().trim();
        if row.is_empty() {
            continue;
        }
        let location = format!("make_unmake_cases.txt:{}", index + 1);
        let fields: Vec<_> = row.split('|').map(str::trim).collect();
        let (name, fen, required) = match fields[..] {
            [name, fen, moves] if !fields.contains(&"") => (name, fen, moves),
            _ => panic!("{} expected name | FEN | required moves", location),
        };
        println!("{name} at depth {depth} | {fen}");
        let mut state = GameState::from_fen(fen)
            .unwrap_or_else(|err| panic!("{} invalid FEN: {:?}", location, err));
        // A missing move would silently drop its entire branch from the walk.
        for expected in required.split_whitespace() {
            assert!(
                state
                    .position
                    .legal_moves()
                    .any(|mv| mv.to_string() == expected),
                "{} ({}) missing {}",
                location,
                name,
                expected
            );
        }
        let pairs = walk(&mut state, depth, &mut Vec::new());
        println!("  {pairs} make/unmake pairs checked");
        checked += 1;
    }
    assert!(checked > 0, "make_unmake_cases.txt contains no cases");
}

#[test]
fn restores_every_parent() {
    check_positions(3);
}

#[test]
#[ignore = "deep traversal, run with --release --test make_unmake -- --ignored"]
fn restores_every_parent_deep() {
    check_positions(5);
}
