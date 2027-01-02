// The chat bar's model: the tabs and the link beside them. Pure: no DOM
// and no library.

/**
 * @param {{ name: string, waiting?: boolean }[]} factories
 * @param {string | null} current
 * @param {string | undefined} domain chat.<domain>: the other sites are under it
 * @param {string | null} come the tab to mark: the one the address named, which came late
 */
export function barView(factories, current, domain, come = null) {
  return {
    tabs: factories.map((f) => ({ name: f.name, on: f.name === current, waiting: Boolean(f.waiting), come: f.name === come })),
    dashboard:
      domain && current ? { href: "//" + current + "." + domain + "/", text: current + " dashboard ↗" } : { href: null, text: "" },
  };
}
