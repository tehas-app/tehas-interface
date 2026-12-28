// The oracle's settings for the industry's prototype and its built pages.
// Paths are relative to this file. The built run starts the program of this
// repository over a made-up industry that has the prototype's sample world
// (crates/program/examples/oracle), on a free port.

export default {
  // The prototype, served without a build, and the scenarios run on it.
  prototype: "../index.html",
  scenarios: "./scenarios.js",
  // How the prototype's address names a sample world (`p.goto(route, name)`).
  sample: (name) => "?sample=" + encodeURIComponent(name),
  // jsdom has no confirm(); the milestones' presses ask one. Yes, here.
  standIns: (w) => {
    w.confirm = () => true;
  },
  // Which of the two a scenario runs on, for what rightly differs: "prototype"
  // or "built".
  methods: (_, target) => ({ target }),
  built: {
    // The pages answer under this base too, and at their own absolute paths,
    // which the links in the markup carry.
    base: "/w",
    fixture: {
      command: "cargo",
      args: ["run", "--quiet", "--locked", "-p", "tehas-interface-program", "--example", "oracle", "--", "{scratch}"],
      // The first group is the address. The kit reads the line as it arrives,
      // in pieces, so the pattern waits for its end: a piece may stop before
      // the port.
      ready: /oracle: listening on (http:\/\/\S+)\r?\n/,
    },
    page: {
      module: "./built-page.js",
      export: "start",
      // The module's export is the boot itself: the kit's page is what it
      // returns, with its `stop` for when the driver closes the page.
      start: (P, o) => P(o),
    },
    // A fresh world before each page: the sample the scenario asked for,
    // or the default world.
    reset: {
      path: "/__oracle/reset",
      body: (sample) => JSON.stringify(sample ? { sample } : {}),
    },
    // A page's streams stay open for good, so the waits do not count them as
    // calls still out.
    live: (url, accept) =>
      String(accept || "").toLowerCase().includes("text/event-stream") ||
      /\/(events|live)$/.test(new URL(url).pathname),
  },
};
