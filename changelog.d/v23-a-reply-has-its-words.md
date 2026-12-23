- On the ticket page "Reply to the planner" opens a form for the words of the
  reply, up to 4,000 characters (tehas-app/tehas-interface#108). An empty or too
  long reply is told there and not sent.
- The words stay in the form until the reply is taken: after a refusal, when it
  is not known whether it was done, and when the page draws itself anew. When
  another question waits by then, the page says so, and sends the words only once
  the person has said that they are for it. When the question changes again under
  that warning, the page says that too, and the next press only takes note of it.
- When the ticket takes no reply just now, the form says why.
- tehas-interface-pages: `ticket_parts::REPLY_MAX`, the longest reply, is new.
