- The table of the pages' routes says what industry 2.2 says about who may see
  a page (tehas-app/tehas-interface#139). A page or file of one factory follows
  its repository, a new word in the table: anyone may read it while the
  repository is public, but for a ticket's data and events, which ask for a
  sign-in, and its readers alone while it is private. The releases follow it
  too and are no longer open to all. Every press of a person still needs a
  sign-in. The Interface's program cannot ask about a repository yet, so it
  still asks for a sign-in on each of these pages. The page of one annex view,
  `/v/<part>/<view>`, is in the table. This changes what the crates offer:
  `Audience::FollowsRepository` in tehas-interface-routes and
  `Handler::ViewPage` in tehas-interface-pages.
