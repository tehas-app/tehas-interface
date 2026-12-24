- The pages of the chat, a ticket, the landing and a factory follow their streams in
  one way (tehas-app/tehas-interface#108). While the server does not answer, or
  after the connection broke, a page asks again by itself, after 2 s at first and
  30 s at the most, each page a little apart from the others. A tab that nobody
  looks at asks every five minutes after its first tries, and at once when it is
  shown.
- Meanwhile a line on the page says that it is not up to date, and why. The line
  goes when the page is up to date again.
- When the person is signed out, may not read the page or there is no such page,
  the line says that, and the page asks for its stream no more. A ticket that was
  shown stays on the page, with what was typed in it.
