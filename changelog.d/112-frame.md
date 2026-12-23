- An annex signs a person in inside its frame through the program
  (tehas-app/tehas-interface#112): `/auth/frame` asks industry for the one-use
  code and posts it to the origin it was asked with, and to no other. Industry
  says whose origin that is, and its refusal is shown as it says it, but for one
  that holds the origin or the challenge. Whoever is not signed in signs in first
  and comes back to the same page. The origin and the challenge each have to be
  there once and whole.
- The program passes `/annex/<name>/` on to industry for every annex, not for
  Obeya alone, and from the landing site alone, where industry answers it. A
  name of another shape is a path nobody knows.
- The Room page speaks of any annex, not of Obeya alone.
- What the crates offer changes with it.
  - tehas-interface-auth, gone: `Seat`, `Served`, `challenge`,
    `SignIn::take_frame`, `Given::obeya`, and of `Auth` `frame_code`,
    `frame_take`, `frame_person`, `frame_alive` and `frame_end`. Industry keeps
    the codes and sessions of frames.
  - tehas-interface-auth, new: `Exchange::frame`, which every `Exchange` has to
    have, and its answer, `Framed`.
