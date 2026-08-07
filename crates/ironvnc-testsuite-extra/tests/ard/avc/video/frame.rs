use ironard_avc_impl::{Frame, ParityPacket};
use rstest::rstest;

fn parity_packet(sequence_number: u16, is_start: bool, is_end: bool, end_of_frame: bool) -> ParityPacket {
    ParityPacket {
        sequence_number,
        is_start,
        is_end,
        end_of_frame,
        ..Default::default()
    }
}

fn frame_with_parity_packets(parity_packets: Vec<ParityPacket>) -> Frame {
    let mut frame = Frame::default();
    let mut insert_after_index = frame.parity_list.first_index();

    for parity_packet in parity_packets {
        frame.parity_list.insert_after(insert_after_index, parity_packet);
        insert_after_index = frame.parity_list.next_index(insert_after_index);
    }

    frame
}

#[rstest]
#[case::single_packet_complete(
    vec![parity_packet(10, true, true, true)],
    None,
    true,
    None
)]
#[case::empty_parity_list(
    vec![],
    None,
    false,
    None
)]
#[case::invalid_first_parity_packet(
    vec![parity_packet(10, false, false, true)],
    None,
    false,
    None
)]
#[case::missing_end_of_frame_marker(
    vec![
        parity_packet(10, true, false, false),
        parity_packet(11, false, true, false),
    ],
    None,
    false,
    None
)]
#[case::missing_middle_parity_packet(
    vec![
        parity_packet(10, true, false, false),
        parity_packet(13, false, true, true),
    ],
    None,
    false,
    None
)]
#[case::updates_highest_sequence_number(
    vec![
        parity_packet(10, true, false, false),
        parity_packet(11, false, false, false),
        parity_packet(12, false, true, true),
    ],
    Some(0),
    true,
    Some(12)
)]
#[case::keeps_highest_sequence_number_when_wraparound_diff_is_large(
    vec![parity_packet(0, true, true, true)],
    Some(1000),
    true,
    Some(1000)
)]
#[case::missing_packet_at_wrap_boundary(
    vec![
        parity_packet(u16::MAX - 2, true, false, false),
        parity_packet(u16::MAX - 1, false, false, false),
        // Packets u16::MAX, 0 is missing.
        parity_packet(1, false, true, true),
    ],
    None,
    false,
    None
)]
fn frame_is_frame_complete(
    #[case] parity_packets: Vec<ParityPacket>,
    #[case] initial_highest_sequence_number: Option<u16>,
    #[case] expected_is_complete: bool,
    #[case] expected_highest_sequence_number: Option<u16>,
) {
    let frame = frame_with_parity_packets(parity_packets);

    let is_complete = match initial_highest_sequence_number {
        Some(mut highest_sequence_number) => {
            let is_complete = frame.is_frame_complete(Some(&mut highest_sequence_number));
            assert_eq!(Some(highest_sequence_number), expected_highest_sequence_number);
            is_complete
        }
        None => {
            assert!(expected_highest_sequence_number.is_none());
            frame.is_frame_complete(None)
        }
    };

    assert_eq!(is_complete, expected_is_complete);
}
