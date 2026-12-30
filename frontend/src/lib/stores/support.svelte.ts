// The one Support dialog, mounted by the layout and opened from every "Support" button.
let open = $state(false);

export function getSupport() {
  return {
    get open() {
      return open;
    },
  };
}

export function openSupportDialog() {
  open = true;
}

export function closeSupportDialog() {
  open = false;
}
