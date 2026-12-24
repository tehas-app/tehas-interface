- The program has limits of its own.
  - At most 128 reads go out over `ui.sock` at once. One more waits up to 2
    seconds for a place, and then counts as not answered. A press, a passed-on
    call and the calls of a sign-in never wait for one.
  - Up to 32 connections stay open for the next reads, and an idle one is
    closed within a minute. A passed-on call has a connection of its own.
  - A read's answer has at most 64 MiB, and one event of a stream 8 MiB, its
    id and its name included. A stream with a longer one ends.
  - A request with no `Host`, with two, or with one that is no name and port is
    answered 400. `/health` answers all the same.
  - The program does not start when `hello` names one host for two sites, a host
    with an empty part, or a web host that is no name. A page shows at most 40
    characters of the code host's label.
  - tehas-interface-inside: `Inside::known_at_once` and `is_host` are new.
