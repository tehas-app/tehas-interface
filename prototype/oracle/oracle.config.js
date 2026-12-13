// The oracle's settings for the industry's prototype.
// Paths are relative to this file. The built run stays in industry until
// B7 (the plan's risk R6): the prototype run only.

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
};
