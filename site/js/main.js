const preview = document.querySelector("dialog");
const image = preview.querySelector("img");

for (const link of document.querySelectorAll(".gallery a")) {
  link.addEventListener("click", event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || !preview.showModal) return;
    event.preventDefault();
    image.src = link.href;
    image.alt = link.querySelector("img").alt;
    preview.showModal();
  });
}
