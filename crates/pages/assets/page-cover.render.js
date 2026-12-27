// What a page shows once a load does not help any more, though somebody else than its
// person is signed in (page-press.wire.js): one sentence, and nothing else.

/** Takes the page's own content away and shows the sentence, with a link that loads `at`. @param {string} at */
export function cover(at) {
  const said = document.createElement("p");
  said.className = "shell-said";
  said.setAttribute("role", "alert");
  const again = document.createElement("a");
  again.href = at;
  again.textContent = "Load the page again";
  said.append("You are signed in to another account now. ", again, " to go on.");
  document.body.replaceChildren(said);
}
