use std::fmt::{self, Write};

use crate::play::{
    constants::{PIECES, SQUARES},
    types::{Piece, Square},
};

use super::{
    error::{MoveError, MoveErrorType},
    types::{CastlingRight, CastlingRights, Color, Direction, File, PieceType},
    GameState,
};

///
///
pub fn make_move(mv: Move, state: &mut GameState) -> Result<(), MoveError> {
    let piece_on_from = state
        .position
        .board
        .piece(&mv.from_sq())
        .ok_or(MoveError::new(MoveErrorType::NoPieceOnSquareError(mv.from_sq())))?;
    if piece_on_from.color() != state.position.side_to_move {
        return Err(MoveError::new(MoveErrorType::StateMismatch(
            "piece on from_sq is not side to move".to_string(),
        )));
    }

    if mv.captured().is_some() & !mv.en_passant() {
        state.position.board.remove_piece(mv.to_sq())?;
    } else if mv.captured().is_some() & mv.en_passant() {
        // Captured pawn is on same file as to_sq (ep square), same rank as from_sq (the rank the capturing pawn came from).
        // dxe6: from_sq=d5 (rank 5), to_sq=e6 (rank 6) -> remove from e5 = to_sq+South. dxe3: from_sq=d4 (rank 4), to_sq=e3 (rank 3) -> remove from e4 = to_sq+North.
        let ep_sq = state.position.en_passant.ok_or_else(|| {
            MoveError::new(MoveErrorType::StateMismatch("Expected en_passant".to_string()))
        })?;
        let dir = if mv.from_sq().rank() > mv.to_sq().rank() {
            Direction::North // capturing pawn came from higher rank (e.g. d4->e3), captured is on ep_sq+North
        } else {
            Direction::South // capturing pawn came from lower rank (e.g. d5->e6), captured is on ep_sq+South
        };
        let capture_sq = Square::from_mailbox_no(ep_sq + dir as i8);
        let _ = state.position.board.remove_piece(capture_sq)?;
    }

    state.position.board.move_piece(mv.from_sq(), mv.to_sq())?;
    if mv.castle() {
        if mv.from_sq() == Square::E1 {
            if mv.to_sq() == Square::G1 {
                state.position.board.move_piece(Square::H1, Square::F1)?
            } else if mv.to_sq() == Square::C1 {
                state.position.board.move_piece(Square::A1, Square::D1)?
            }
            state.position.castling_permissions.unset_white_bits();
        } else if mv.from_sq() == Square::E8 {
            if mv.to_sq() == Square::G8 {
                state.position.board.move_piece(Square::H8, Square::F8)?
            } else if mv.to_sq() == Square::C8 {
                state.position.board.move_piece(Square::A8, Square::D8)?
            }

            state.position.castling_permissions.unset_black_bits();
        }
    }
    if (mv.from_sq() == Square::A1)
        & (state.position.board.piece(&Square::A1) == Some(Piece::WhiteRook))
    {
        state.position.castling_permissions.0 &=
            CastlingRights::all().0 - CastlingRight::WhiteQueen as u8;
    } else if (mv.from_sq() == Square::H1)
        & (state.position.board.piece(&Square::H1) == Some(Piece::WhiteRook))
    {
        state.position.castling_permissions.0 &=
            CastlingRights::all().0 - CastlingRight::WhiteKing as u8;
    } else if (mv.from_sq() == Square::A8)
        & (state.position.board.piece(&Square::A8) == Some(Piece::BlackRook))
    {
        state.position.castling_permissions.0 &=
            CastlingRights::all().0 - CastlingRight::BlackQueen as u8;
    } else if (mv.from_sq() == Square::H8)
        & (state.position.board.piece(&Square::H8) == Some(Piece::BlackRook))
    {
        state.position.castling_permissions.0 &=
            CastlingRights::all().0 - CastlingRight::BlackKing as u8;
    };

    // Save en_passant before we change it (so unmake can restore it).
    state.position.en_passant_history.push(state.position.en_passant);

    if mv.pawn_start() {
        // en_passant = square passed over (one step from to_sq toward from_sq). g2->g4: passed = g3 = to_sq+South. g7->g5: passed = g6 = to_sq+North.
        let dir = if mv.to_sq().rank() > mv.from_sq().rank() {
            Direction::South // pawn moved to higher rank (e.g. g2->g4), passed square is one rank back
        } else {
            Direction::North // pawn moved to lower rank (e.g. g7->g5), passed square is one rank back
        };
        let sq = Square::from_mailbox_no(mv.to_sq() + dir as i8);
        state.position.en_passant = Some(sq);
    } else {
        state.position.en_passant = None;
    }

    // TODO: pos key

    if let Some(piece) = mv.promoted() {
        state.position.board.remove_piece(mv.to_sq())?;
        state.position.board.add_piece(piece, mv.to_sq())?;
    }

    state.fifty_move_counter_hist.push(state.fifty_move_counter);
    if mv.captured().is_some() || piece_on_from.piece_type() == PieceType::Pawn {
        state.fifty_move_counter = 0;
    } else {
        state.fifty_move_counter += 1;
    }

    state.ply += 1;
    state.position.flip_side();
    state
        .position
        .castling_perms_history
        .push(state.position.castling_permissions);

    Ok(())
}

///
///
pub fn unmake_move(mv: Move, state: &mut GameState) -> Result<(), MoveError> {
    // For en passant, restore the captured pawn first (to the empty capture square),
    // then move the capturing pawn back. Otherwise move_piece(to_sq, from_sq) can
    // hit "square already taken" when from_sq is still occupied by a friendly pawn
    // from a sibling branch (e.g. unmake g5->h6 then make h5->g6).
    if mv.en_passant() {
        // Captured pawn is on same file as to_sq, same rank as from_sq (the rank the capturing pawn came from).
        // dxe6: from_sq=d5 (rank 5), to_sq=e6 (rank 6) -> captured on e5 = to_sq+South. dxe3: from_sq=d4 (rank 4), to_sq=e3 (rank 3) -> captured on e4 = to_sq+North.
        let dir = if mv.from_sq().rank() > mv.to_sq().rank() {
            Direction::North // capturing pawn came from higher rank (e.g. d4->e3), captured is on to_sq+North
        } else {
            Direction::South // capturing pawn came from lower rank (e.g. d5->e6), captured is on to_sq+South
        };
        let capture_sq = Square::from_mailbox_no(mv.to_sq() + dir as i8);
        let captured_pawn = mv.captured().expect("en passant move has captured piece");
        state.position.board.add_piece(captured_pawn, capture_sq)?;
        state.position.board.move_piece(mv.to_sq(), mv.from_sq())?;
    } else {
        if let Some(piece) = mv.promoted() {
            state.position.board.remove_piece(mv.to_sq())?;
            let pawn = match piece.color() {
                Color::White => Piece::WhitePawn,
                Color::Black => Piece::BlackPawn,
            };
            state.position.board.add_piece(pawn, mv.from_sq())?;
        } else {
            state.position.board.move_piece(mv.to_sq(), mv.from_sq())?;
        }

        if let Some(piece) = mv.captured() {
            state.position.board.add_piece(piece, mv.to_sq())?;
        }
    }

    // TODO: idk about the first castling condition

    if mv.pawn_start() {}

    state.ply -= 1;
    state.position.flip_side();

    state.fifty_move_counter = state.fifty_move_counter_hist.pop().ok_or(MoveError::new(
        MoveErrorType::InsufficientHistory("fifty_move_counter".to_string()),
    ))?;

    state.position.en_passant = state
        .position
        .en_passant_history
        .pop()
        .ok_or(MoveError::new(MoveErrorType::InsufficientHistory(
            "en_passant".to_string(),
        )))?;

    state.position.castling_permissions =
        state
            .position
            .castling_perms_history
            .pop()
            .ok_or(MoveError::new(MoveErrorType::InsufficientHistory(
                "castling_permissions".to_string(),
            )))?;

    Ok(())
}

const MOVE_LIST_SIZE: usize = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum MoveType {
    Normal,
    Promotion,
    EnPassant,
    Castle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Move {
    repr: u32,
    pub score: i8,
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let from_file = &self.from_sq().file();
        let from_rank = &self.from_sq().rank();
        let to_file = &self.to_sq().file();
        let to_rank = &self.to_sq().rank();

        if self.castle() & (*to_file == File::C) {
            f.write_str("0-0-0");
        } else if self.castle() & (*to_file == File::G) {
            f.write_str("0-0");
        } else {
            f.write_char(from_file.into())?;
            f.write_char(from_rank.into())?;
            f.write_char(to_file.into())?;
            f.write_char(to_rank.into())?;
            if let Some(piece) = self.promoted() {
                let piece_c: char = piece.into();
                f.write_char(piece_c.to_ascii_lowercase())?
            }
        }
        Ok(())
    }
}

impl Move {
    pub fn empty() -> Move {
        Move {
            repr: 0x0,
            score: 0,
        }
    }

    pub fn new(
        from: Square,
        to: Square,
        captured: Option<Piece>,
        promoted: Option<Piece>,
        en_passant: bool,
        pawn_start: bool,
        castle: bool,
    ) -> Move {
        let from_sq_bits = from as u32;
        let to_sq_bits = (to as u32) << 6;
        let captured_piece_bits = match captured {
            Some(piece) => piece as u32 + 1,
            None => 0x0,
        } << 12;
        let promoted_piece_bits = match promoted {
            Some(piece) => piece as u32 + 1,
            None => 0x0,
        } << 16;
        let en_passant_bit = if en_passant { 0b1 << 20 } else { 0b0 << 20 };
        let pawn_start_bit = if pawn_start { 0b1 << 21 } else { 0b0 << 21 };
        let castle_bit = if castle { 0b1 << 22 } else { 0b0 << 22 };

        Move {
            repr: from_sq_bits
                | to_sq_bits
                | captured_piece_bits
                | promoted_piece_bits
                | en_passant_bit
                | pawn_start_bit
                | castle_bit,
            score: 0,
        }
    }

    pub fn from_sq(&self) -> Square {
        let idx = self.repr & 0x3F;
        SQUARES[idx as usize]
    }

    pub fn to_sq(&self) -> Square {
        let idx = (self.repr >> 6) & 0x3F;
        SQUARES[idx as usize]
    }

    pub fn captured(&self) -> Option<Piece> {
        let idx = (self.repr >> 12) & 0xF;
        if idx == 0 {
            None
        } else {
            Some(PIECES[idx as usize - 1])
        }
    }

    pub fn promoted(&self) -> Option<Piece> {
        let idx = (self.repr >> 16) & 0xF;
        if idx == 0 {
            None
        } else {
            Some(PIECES[idx as usize - 1])
        }
    }

    pub fn en_passant(&self) -> bool {
        ((self.repr >> 20) & (0b1 as u32)) == 0b1
    }

    pub fn move_type(&self) -> MoveType {
        if self.en_passant() {
            MoveType::EnPassant
        } else if self.castle() {
            MoveType::Castle
        } else if self.promoted().is_some() {
            MoveType::Promotion
        } else {
            MoveType::Normal
        }
    }

    pub fn pawn_start(&self) -> bool {
        ((self.repr >> 21) & (0b1 as u32)) == 0b1
    }

    pub fn castle(&self) -> bool {
        ((self.repr >> 22) & (0b1 as u32)) == 0b1
    }

    pub fn is_placeholder(&self) -> bool {
        self.repr == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MoveList {
    inner: [Move; MOVE_LIST_SIZE],
    count: u8,
    pos: u8,
}

impl Iterator for MoveList {
    type Item = Move;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos == self.count {
            None
        } else {
            let idx = self.pos as usize;
            self.pos += 1;
            Some(self.inner[idx])
        }
    }
}

impl MoveList {
    pub fn new(v: Vec<Move>) -> MoveList {
        let mut l = MoveList::empty();
        for el in v {
            l.push(el)
        }
        l
    }

    pub fn empty() -> MoveList {
        MoveList {
            inner: [Move::empty(); MOVE_LIST_SIZE],
            count: 0,
            pos: 0,
        }
    }

    pub fn sorted(&self) -> MoveList {
        let mut v = self.inner.to_vec();
        let _ = v.sort();
        MoveList::new(v)
    }

    pub fn push(&mut self, mv: Move) -> () {
        if self.count == MOVE_LIST_SIZE as u8 {
            panic!("MoveList full!");
        }
        self.inner[self.count as usize] = mv;
        self.count += 1;
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    pub fn contains(&self, mv: &Move) -> bool {
        (0..self.count as usize).any(|i| self.inner[i] == *mv)
    }

    // TODO: add accessor for nonempty moves as vec
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn test_move_display() {
        let mv = Move::new(Square::C3, Square::C4, None, None, false, false, false);
        assert_eq!(format!("{}", mv), "c3c4");

        let mv = Move::new(
            Square::H7,
            Square::H8,
            None,
            Some(Piece::WhiteQueen),
            false,
            false,
            false,
        );
        assert_eq!(format!("{}", mv), "h7h8q");
    }

    #[test]
    fn test_move_new() {
        let mv = Move::new(Square::C3, Square::C4, None, None, false, false, false);
        assert_eq!(mv.from_sq(), Square::C3);
        assert_eq!(mv.to_sq(), Square::C4);
        assert!(mv.captured().is_none());
        assert!(mv.promoted().is_none());
        assert!(!mv.en_passant());
        assert!(!mv.pawn_start());
        assert!(!mv.castle());

        let mv = Move::new(
            Square::H8,
            Square::H7,
            Some(Piece::BlackBishop),
            None,
            false,
            false,
            false,
        );
        assert_eq!(mv.from_sq(), Square::H8);
        assert_eq!(mv.to_sq(), Square::H7);
        assert_eq!(mv.captured(), Some(Piece::BlackBishop));
        assert!(mv.promoted().is_none());
        assert!(!mv.en_passant());
        assert!(!mv.pawn_start());
        assert!(!mv.castle());

        let mv = Move::new(
            Square::D5,
            Square::H1,
            Some(Piece::WhiteKnight),
            Some(Piece::BlackQueen),
            false,
            false,
            false,
        );
        assert_eq!(mv.from_sq(), Square::D5);
        assert_eq!(mv.to_sq(), Square::H1);
        assert_eq!(mv.captured(), Some(Piece::WhiteKnight));
        assert_eq!(mv.promoted(), Some(Piece::BlackQueen));
        assert!(!mv.en_passant());
        assert!(!mv.pawn_start());
        assert!(!mv.castle());

        let mv = Move::new(Square::A2, Square::A4, None, None, true, true, false);
        assert_eq!(mv.from_sq(), Square::A2);
        assert_eq!(mv.to_sq(), Square::A4);
        assert!(mv.captured().is_none());
        assert!(mv.promoted().is_none());
        assert!(mv.en_passant());
        assert!(mv.pawn_start());
        assert!(!mv.castle());

        let mv = Move::new(Square::E1, Square::B1, None, None, false, false, true);
        assert_eq!(mv.from_sq(), Square::E1);
        assert_eq!(mv.to_sq(), Square::B1);
        assert!(mv.captured().is_none());
        assert!(mv.promoted().is_none());
        assert!(!mv.en_passant());
        assert!(!mv.pawn_start());
        assert!(mv.castle());
    }

    fn assert_round_trip(state: &mut GameState, original: &GameState, mv: Move) {
        make_move(mv, state).unwrap_or_else(|err| panic!("make {mv}: {err:?}"));
        unmake_move(mv, state).unwrap_or_else(|err| panic!("unmake {mv}: {err:?}"));
        assert_eq!(&*state, original, "state changed after undoing {mv}");
    }

    #[test]
    fn test_make_unmake_startpos() {
        let mut state = GameState::default();
        let original = state.clone();
        let moves = state.position.legal_moves();
        assert_eq!(moves.count(), 20);

        for mv in moves {
            assert_round_trip(&mut state, &original, mv);
        }
    }

    #[test]
    fn test_make_unmake_pawn_push_after_knight_move() {
        // Start with a nonzero clock and a previous move on the history stacks.
        let mut state = GameState::default();
        let knight = Move::new(Square::G1, Square::F3, None, None, false, false, false);
        make_move(knight, &mut state).unwrap();
        assert_eq!(state.fifty_move_counter, 1);

        let original = state.clone();
        let push = Move::new(Square::D7, Square::D5, None, None, false, true, false);
        assert_round_trip(&mut state, &original, push);
    }

    #[test]
    fn test_make_unmake_capture_resets_halfmove_clock() {
        let mut state = GameState::from_fen("4k3/8/8/3p4/8/2N5/8/4K3 w - - 7 5").unwrap();
        // FEN parsing does not yet load the halfmove clock.
        state.fifty_move_counter = 7;
        let original = state.clone();
        let mv = Move::new(
            Square::C3,
            Square::D5,
            Some(Piece::BlackPawn),
            None,
            false,
            false,
            false,
        );
        make_move(mv, &mut state).unwrap();
        assert_eq!(state.fifty_move_counter, 0);
        unmake_move(mv, &mut state).unwrap();
        assert_eq!(state, original);
    }

    #[test]
    fn test_make_unmake_promotions_from_same_position() {
        // White can promote on b8 or capture the rook on a8 and promote.
        let mut state = GameState::from_fen("r3k3/1P6/8/8/8/8/8/4K3 w q - 0 1").unwrap();
        let original = state.clone();
        let mut quiet = false;
        let mut capture = false;
        for mv in state.position.legal_moves().filter(|m| m.promoted().is_some()) {
            quiet |= mv.captured().is_none();
            capture |= mv.captured().is_some();
            assert_round_trip(&mut state, &original, mv);
        }
        assert!(quiet && capture, "expected both quiet and capture promotions");
    }

    #[test]
    fn test_make_unmake_move_simple() {
        let mut state = GameState::default();
        let mv = Move::new(Square::A2, Square::A3, None, None, false, false, false);
        assert_eq!(state.position.board.piece(&Square::A3), None);
        assert_eq!(state.fifty_move_counter, 0);
        assert_eq!(state.ply, 0);
        assert!(make_move(mv, &mut state).is_ok());
        assert_eq!(
            state.position.board.piece(&Square::A3),
            Some(Piece::WhitePawn)
        );
        assert_eq!(state.fifty_move_counter, 0);
        assert_eq!(state.ply, 1);
        assert!(unmake_move(mv, &mut state).is_ok());
        assert_eq!(state.position.board.piece(&Square::A3), None);
        assert_eq!(state.fifty_move_counter, 0);
        assert_eq!(state.ply, 0);
    }

    #[test]
    fn test_make_unmake_move_castling() {
        use Square::*;
        for (side, from, to, rook_from, rook_to, king, rook) in [
            ("w", E1, G1, H1, F1, Piece::WhiteKing, Piece::WhiteRook),
            ("w", E1, C1, A1, D1, Piece::WhiteKing, Piece::WhiteRook),
            ("b", E8, G8, H8, F8, Piece::BlackKing, Piece::BlackRook),
            ("b", E8, C8, A8, D8, Piece::BlackKing, Piece::BlackRook),
        ] {
            let fen = format!("r3k2r/8/8/8/8/8/8/R3K2R {side} KQkq - 0 1");
            let mut state = GameState::from_fen(fen).unwrap();
            let original = state.clone();
            let mv = Move::new(from, to, None, None, false, false, true);
            make_move(mv, &mut state).unwrap();
            assert_eq!(state.position.board.piece(&from), None);
            assert_eq!(state.position.board.piece(&rook_from), None);
            assert_eq!(state.position.board.piece(&to), Some(king));
            assert_eq!(state.position.board.piece(&rook_to), Some(rook));
            unmake_move(mv, &mut state).unwrap();
            assert_eq!(state, original, "undo {from:?} to {to:?}");
        }
    }

    #[test]
    fn test_make_unmake_move_en_passant() {
        let white_ep_fen = "rnbqkbnr/ppp3pp/4p3/3p4/3P1p2/2N5/PPP1PPPP/R1BQKBNR w KQkq - 0 1";
        let mut white_ep_state = GameState::from_fen(white_ep_fen).unwrap();

        let pawn_start_mv = Move::new(Square::E2, Square::E4, None, None, false, true, false);
        let capture_mv = Move::new(
            Square::F4,
            Square::E3,
            Some(Piece::WhitePawn),
            None,
            true,
            false,
            false,
        );

        // make pawn start move
        assert!(make_move(pawn_start_mv, &mut white_ep_state).is_ok());
        assert_eq!(white_ep_state.position.en_passant, Some(Square::E3));

        let before_capture = white_ep_state.clone();

        // make capture move
        assert!(make_move(capture_mv, &mut white_ep_state).is_ok());
        assert_eq!(white_ep_state.position.en_passant, None);
        assert_eq!(
            white_ep_state.position.board.piece(&Square::E3),
            Some(Piece::BlackPawn)
        );
        assert_eq!(white_ep_state.position.board.piece(&Square::E4), None);

        // unmake capture move
        assert!(unmake_move(capture_mv, &mut white_ep_state).is_ok());
        assert_eq!(white_ep_state.position.en_passant, Some(Square::E3));
        assert_eq!(
            white_ep_state.position.board.piece(&Square::E4),
            Some(Piece::WhitePawn)
        );
        assert_eq!(
            white_ep_state.position.board.piece(&Square::F4),
            Some(Piece::BlackPawn)
        );
        assert!(!white_ep_state.position.board.sq_taken(Square::E3));

        assert_eq!(white_ep_state, before_capture);

        // unmake pawn start move
        assert!(unmake_move(pawn_start_mv, &mut white_ep_state).is_ok());
        assert_eq!(white_ep_state.position.en_passant, None);
        assert_eq!(
            white_ep_state.position.board.piece(&Square::E2),
            Some(Piece::WhitePawn)
        );
    }

    #[test]
    fn test_make_unmake_en_passant_h5g6() {
        // Black just played g7-g5. White can capture on g6.
        let mut state = GameState::from_fen("7k/8/8/6pP/8/8/8/K7 w - g6 0 2").unwrap();
        let original = state.clone();
        let mv = Move::new(
            Square::H5, Square::G6, Some(Piece::BlackPawn), None, true, false, false,
        );
        assert_eq!(state.position.board.piece(&Square::H5), Some(Piece::WhitePawn));
        assert_eq!(state.position.board.piece(&Square::G5), Some(Piece::BlackPawn));
        assert_eq!(state.position.en_passant, Some(Square::G6));
        assert_eq!(mv.captured(), Some(Piece::BlackPawn));
        make_move(mv, &mut state).unwrap();
        assert_eq!(state.position.board.piece(&Square::G6), Some(Piece::WhitePawn));
        assert_eq!(state.position.board.piece(&Square::G5), None);
        assert_eq!(state.position.board.piece(&Square::H5), None);
        assert_eq!(state.position.en_passant, None);
        unmake_move(mv, &mut state).unwrap();
        assert_eq!(state, original);
    }

    #[test]
    fn test_make_unmake_move_capture() {
        let starting_fen = "rnbqkb1r/ppp1pppp/5n2/3p2B1/3P4/2N5/PPP1PPPP/R2QKBNR w KQkq - 0 1";
        let mut state = GameState::from_fen(starting_fen).unwrap();

        let capture_black_knight_f6 = Move::new(
            Square::G5,
            Square::F6,
            Some(Piece::BlackKnight),
            None,
            false,
            false,
            false,
        );
        let capture_white_bishop_f6 = Move::new(
            Square::E7,
            Square::F6,
            Some(Piece::WhiteBishop),
            None,
            false,
            false,
            false,
        );

        // TODO: check on material diffs
        assert!(make_move(capture_black_knight_f6, &mut state).is_ok());
        assert_eq!(
            state.position.board.piece(&Square::F6),
            Some(Piece::WhiteBishop)
        );

        assert!(make_move(capture_white_bishop_f6, &mut state).is_ok());
        assert_eq!(
            state.position.board.piece(&Square::F6),
            Some(Piece::BlackPawn)
        );

        assert!(unmake_move(capture_white_bishop_f6, &mut state).is_ok());
        assert_eq!(
            state.position.board.piece(&Square::F6),
            Some(Piece::WhiteBishop)
        );

        assert!(unmake_move(capture_black_knight_f6, &mut state).is_ok());
        assert_eq!(
            state.position.board.piece(&Square::F6),
            Some(Piece::BlackKnight)
        );
    }

    #[test]
    fn test_make_unmake_move_promotion() {
        let fen = "8/6P1/8/8/1B1k4/8/1K3n1p/8 b - - 0 1";
        let mut state = GameState::from_fen(fen).unwrap();

        let black_h2_promo = Move::new(
            Square::H2,
            Square::H1,
            None,
            Some(Piece::BlackQueen),
            false,
            false,
            false,
        );
        let white_g7_promo = Move::new(
            Square::G7,
            Square::G8,
            None,
            Some(Piece::WhiteQueen),
            false,
            false,
            false,
        );

        assert!(make_move(black_h2_promo, &mut state).is_ok());
        assert!(make_move(white_g7_promo, &mut state).is_ok());
        assert!(unmake_move(white_g7_promo, &mut state).is_ok());
        assert!(unmake_move(black_h2_promo, &mut state).is_ok());
    }

    #[test]
    fn test_make_unmake_move_capture_promotion() {
        let fen = "6b1/5P2/7n/8/8/2K5/4k2p/6R1 w - - 0 1";
        let mut state = GameState::from_fen(fen).unwrap();

        let white_take_g8_promo = Move::new(
            Square::F7,
            Square::G8,
            Some(Piece::BlackBishop),
            Some(Piece::WhiteQueen),
            false,
            false,
            false,
        );
        let black_take_g1_promo = Move::new(
            Square::H2,
            Square::G1,
            Some(Piece::WhiteRook),
            Some(Piece::BlackQueen),
            false,
            false,
            false,
        );

        assert!(make_move(white_take_g8_promo, &mut state).is_ok());
        assert!(make_move(black_take_g1_promo, &mut state).is_ok());
        assert!(unmake_move(black_take_g1_promo, &mut state).is_ok());
        assert!(unmake_move(white_take_g8_promo, &mut state).is_ok());
    }

    #[test]
    fn test_make_unmake_move_pawn_start() {
        let mut state = GameState::default();
        let original = state.clone();
        let mv = Move::new(Square::E2, Square::E4, None, None, false, true, false);
        make_move(mv, &mut state).unwrap();
        assert_eq!(state.position.board.piece(&Square::E2), None);
        assert_eq!(state.position.board.piece(&Square::E4), Some(Piece::WhitePawn));
        assert_eq!(state.position.en_passant, Some(Square::E3));
        assert_eq!(state.position.side_to_move, Color::Black);
        unmake_move(mv, &mut state).unwrap();
        assert_eq!(state, original);
    }

    #[test]
    fn test_move_list_push() {
        let mut l = MoveList::empty();
        assert_eq!(l.count, 0);
        l.push(Move::empty());
        l.push(Move::empty());
        assert_eq!(l.count, 2);
    }
}
