- The program serves the ticket page on the landing site, the chat's site and a
  factory's host site, with its data and its live events
  (tehas-app/tehas-interface#108). A press on the page still answers 501.
- On the ticket page an answer to a question, and a reply, name the question that
  the page showed, in a new field `question` of the press. When the ticket has
  changed in the meantime, the page says so and draws itself anew.
- When a press on the ticket page has no answer of its own, or a 5xx but for a
  501 or a 503 that says why, the page says that it is not known whether it was
  done, and to look at the ticket before pressing again. On the milestones page
  a 501 that says why is told as it is too.
- tehas-interface-model: `ISSUE_MAX`, the largest number of a ticket, and
  `issue_number`, which reads one from an address, are new.
