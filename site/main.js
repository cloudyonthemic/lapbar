// The question on the front page. It works like the app: the click waits until you answer.
const ride = document.querySelector(".ride");
if (ride) {
  const $ = (s) => ride.querySelector(s);
  const [no, yes, again] = [$(".no"), $(".yes"), $(".again")];
  const show = (state, who, ask) => {
    ride.dataset.state = state;
    $(".who").textContent = who;
    $(".ask").textContent = ask;
    $(".pay").textContent = state === "allowed" ? "Paid" : "Pay $49.00";
    no.hidden = yes.hidden = state !== "held";
    again.hidden = state === "held";
    (state === "held" ? no : again).focus({ preventScroll: true });
  };
  no.onclick = () => show("refused", "You refused it", "Nothing was paid");
  yes.onclick = () => show("allowed", "You allowed it, once", "The click went through");
  again.onclick = () => show("held", "An agent", "Wants to click “Pay $49.00”");
}
