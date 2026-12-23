- A press on a factory's milestones page works in the program
  (tehas-app/tehas-interface#108): a release, a patch, an epic moved, a milestone
  dropped. It goes to industry once, in the name of the person who is signed in,
  with what the page wrote. Industry says who may do it, and its answer is the
  page's.
- Every press of a signed-in person is to go by the one function that this one
  goes by. It takes a press only from a page of the same site, as JSON and up to
  its size, and only while the person's session lives. For who is not signed in a
  press is a 401 on every address, and no longer the sign-in's page on one.
- One press is one call, also when the browser sends it again by itself, as it may
  when the connection ends before the answer. The page gives each press an id, in
  the header `x-industry-press`. A press that comes a second time makes no call
  and gets the answer of the first. The program keeps an id for five minutes after
  its answer. After a restart of the program a press of a
  page from before it is not taken: the page says that it is not known whether it
  was done, and to look before pressing again.
- What a page hears of a press is what is known of it. When industry was not
  reached, it is that nothing was done. When the answer was lost or does not
  read, it is that this is not known, and to look before pressing again.
- On the milestones page nothing can be pressed while a press is under way, also
  when the page reads its data again meanwhile. The read that follows a press has
  30 seconds, and whatever comes of it the buttons can be pressed again. A press
  that has no answer after 160 seconds is told as not known.
- What the crates offer changes with it. In tehas-interface-inside
  `PressAnswer::shown` is new: the answer for the page's script, if its words are
  fit to show. `PressAnswer::title` and `PressAnswer::holder` leave out what is
  not, as a sentence that is too long or has a control character, and give
  `&str`. `PRESS_HEADER` is new, and the calls of the public routes take that
  header out.
