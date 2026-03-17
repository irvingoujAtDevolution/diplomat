# IronVNC fuzzing

## Difference between fuzzing and property testing

`ironvnc` correctness is validated in various ways. Two of these are fuzzing and property testing.
Both of these methods involve feeding random inputs to the API in order to check if the program is
behaving as expected or not.

However,

- Fuzzing is well suited for black-box-like testing.
  Inputs are typically guided by instrumentalizing the code (coverage…) rather than manually informed.

- Property testing requires the developer to describe the interesting inputs and properties to test.

- When fuzzing, some properties are tested as well, but those are typically simple (absence of crash, round-trip…).

- In contrast, property testing is well suited when testing more complex properties.

- With fuzzing, we are actively trying to show that something is (unexpectedly) broken.

- With property testing, we are actively trying to show that the properties are holding (as expected).

## Targets

### `message_decoding`

Tries to find frame length and decode messages from arbitrary binary payloads without panicking.

### `round_trip`

Encodes mostly well-formed arbitrary VNC messages and ensures the round-trip encoding and decoding is consistent. 

"Mostly well-formed" because the `Arbitrary` implementation may generate improper messages that cannot be encoded
(e.g.: encoding a collection with more elements that we can count using an `u32` will trigger a runtime error when encoding).
This is different from the `proptest` generators which should always generate valid messages.
That being said, it should be very hard to encode invalid states using `ironvnc` types.

### `client_connector`

Feeds random payloads to client connector in arbitrary states.

### `encodings`

Tries to decode frames from arbitrary binary payloads without panicking.

### `framebuffer_update`

Encodes arbitrary framebuffer update messages and ensures the round-trip encoding and decoding is consistent.