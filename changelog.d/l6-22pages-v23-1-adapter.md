- **The pages name the adapter by the label industry hands in**, as
  industry 2.2's own pages do: the body's `data-adapter` that the scripts
  read, the sign-in button, the queue's, the milestones' and the ticket
  page's words. Industry names it once with
  `pages::set_adapter(label, web_host)`, beside `set_version`, from its
  shipped entry; until it does, the pages say "the adapter". A ticket's
  links out are checked by `ticket_parts::item_url` on that web host, by
  the rule of the ports' item page reader, in place of `github_url` on
  github.com (`item_url_on` takes the host as an argument).
