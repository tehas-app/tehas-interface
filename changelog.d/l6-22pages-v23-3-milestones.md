- **The Milestones page says a refusal's title as its reason**, as
  industry's does from v2.1.1 (tehas-app/tehas-industry#2952): a read that
  comes back as a refusal in the one problem shape carries its reason in
  `title`, and a person whose sign-in ended saw an empty page. The page now
  says the title, the older `error` text when there is none, and the
  status when it has neither. Its new Node test loads the page against a
  stand-in server.
