/* invideo presentation theme — shared helper.
   1) Injects the real invideo logo into any <span data-lockup="1.5"></span>
      (the number = size in cqw).
   2) Light/dark mode: applies <html data-theme="…">, remembers it in
      localStorage, follows theme broadcasts from the deck index (postMessage),
      and toggles on the `d` key — so a standalone slide and the assembled deck
      always agree.
   Include once per slide: <script src="../../theme.js"></script> */
(function () {
  /* ===== theme ===== */
  var KEY = 'iv-deck-theme';
  function apply(t) { document.documentElement.setAttribute('data-theme', t === 'dark' ? 'dark' : 'light'); }
  function save(t) { try { localStorage.setItem(KEY, t); } catch (_) {} }
  var saved = null;
  try { saved = localStorage.getItem(KEY); } catch (_) {}
  apply(saved || 'light');

  // deck index broadcasts { type:'theme', value:'dark'|'light' } into its iframes
  window.addEventListener('message', function (e) {
    var d = e.data || {};
    if (d.type === 'theme') apply(d.value);
  });
  // other tabs / the index flipping the switch
  window.addEventListener('storage', function (e) {
    if (e.key === KEY) apply(e.newValue || 'light');
  });
  if (window.parent !== window) {
    // inside the deck: forward every key to the index page so navigation and
    // the theme toggle keep working even when focus sits inside the slide iframe
    document.addEventListener('keydown', function (e) {
      try { window.parent.postMessage({ type: 'key', key: e.key }, '*'); } catch (_) {}
    });
  } else {
    // standalone editing: press `d` to flip
    document.addEventListener('keydown', function (e) {
      if (e.key === 'd' || e.key === 'D') {
        var t = document.documentElement.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
        save(t); apply(t);
      }
    });
  }

  /* ===== brand lockup ===== */
  var MARK = '<svg viewBox="0 0 24 24" fill="currentColor" xmlns="http://www.w3.org/2000/svg" style="width:1.4em;height:1.4em"><path fill-rule="evenodd" clip-rule="evenodd" d="M5.11808 13.8171C4.58291 14.1993 3.92575 14.4273 3.21596 14.4273C1.421 14.4273 0 12.9688 0 11.2486C0 9.49091 1.421 8.06982 3.21596 8.06982C3.4367 8.06982 3.65234 8.09131 3.86082 8.13228C4.36545 8.23144 4.95217 7.91904 5.04555 7.41331C5.82297 3.20265 9.5175 0.0202637 14.0494 0.0202637C19.159 0.0202637 23.3106 4.06561 23.3106 9.06907C23.3106 13.1447 20.4349 16.7042 16.5246 17.7835C16.1814 17.8783 15.9487 18.2029 15.9487 18.559C15.9487 21.5035 13.4524 24 10.38 24C7.30764 24 4.87534 21.5035 4.87534 18.559C4.87534 17.1463 5.41159 15.8607 6.29856 14.8943C6.52609 14.6463 6.56642 14.2709 6.38114 13.99C6.11801 13.5911 5.50697 13.5394 5.11808 13.8171ZM12.1467 7.54231C12.1467 6.3999 13.0703 5.47625 14.237 5.47625C15.4036 5.47625 16.3515 6.3999 16.3515 7.54231C16.3515 8.66041 15.4036 9.60836 14.237 9.60836C13.0703 9.60836 12.1467 8.66041 12.1467 7.54231ZM17.5759 7.54231C17.5759 6.3999 18.4995 5.47625 19.6662 5.47625C20.8328 5.47625 21.7807 6.3999 21.7807 7.54231C21.7807 8.66041 20.8328 9.60836 19.6662 9.60836C18.4995 9.60836 17.5759 8.66041 17.5759 7.54231Z"/><path d="M17.9989 21.1593C17.9989 19.5887 19.2687 18.3188 20.8726 18.3188C22.4765 18.3188 23.7797 19.5887 23.7797 21.1593C23.7797 22.6964 22.4765 23.9997 20.8726 23.9997C19.2687 23.9997 17.9989 22.6964 17.9989 21.1593Z"/></svg>';
  var WORD = '<svg viewBox="0 0 104 24" fill="currentColor" height="100%" xmlns="http://www.w3.org/2000/svg"><path d="M94.5625 23.902C89.7624 23.902 86.0461 20.7432 86.0461 15.2928C86.0461 9.81136 89.7933 6.65257 94.5625 6.65257C99.3626 6.65257 103.048 9.81136 103.048 15.2928C103.048 20.7432 99.3626 23.902 94.5625 23.902ZM90.4127 15.2928C90.4127 18.5445 92.3637 20.0929 94.5625 20.0929C96.7612 20.0929 98.6813 18.5445 98.6813 15.2928C98.6813 12.0101 96.7612 10.4617 94.5625 10.4617C92.3637 10.4617 90.4127 12.0101 90.4127 15.2928Z"/><path d="M76.5439 23.902C71.9606 23.902 68.3063 20.7123 68.3063 15.2618C68.3063 9.8733 72.1154 6.65257 76.513 6.65257C81.5609 6.65257 85.0603 10.5236 84.348 16.4077H72.58C72.9516 19.04 74.5 20.3407 76.5439 20.3407C78.1233 20.3407 79.455 19.5974 79.8576 18.2348H84.2861C83.5428 21.7962 80.6008 23.902 76.5439 23.902ZM72.7038 13.4656H79.8576C79.7647 11.3598 78.433 10.214 76.482 10.214C74.7787 10.214 73.2303 11.2359 72.7038 13.4656Z"/><path d="M56.9445 23.902C53.1973 23.902 49.7289 20.8052 49.7289 15.2928C49.7289 9.7494 53.1973 6.65255 56.9445 6.65255C59.1433 6.65255 60.7846 7.4887 61.7756 8.75841V0.365937H66.1422V23.4375H61.9305V21.6413C60.9395 22.973 59.2672 23.902 56.9445 23.902ZM54.1574 15.2928C54.1574 18.5754 55.9226 20.0619 57.9665 20.0619C59.9795 20.0619 61.7756 18.4516 61.7756 15.2928C61.7756 11.9791 60.0104 10.4926 57.9665 10.4926C55.9226 10.4926 54.1574 11.9791 54.1574 15.2928Z"/><path d="M43.2038 23.4375V7.11712H47.5703V23.4375H43.2038Z"/><path d="M45.3704 0C43.7806 0 42.5219 1.25862 42.5219 2.81532C42.5219 4.33891 43.7806 5.63064 45.3704 5.63064C46.9602 5.63064 48.2519 4.33891 48.2519 2.81532C48.2519 1.25862 46.9602 0 45.3704 0Z"/><path d="M7.92282 23.4375V7.1171H12.1345V9.09908C12.8468 7.98422 14.4881 6.65257 17.1205 6.65257C20.8677 6.65257 23.0664 9.25393 23.0664 12.7843V23.4375H18.6999V13.6824C18.6999 11.9482 17.6469 10.4927 15.7579 10.4927C13.8378 10.4927 12.2894 12.0101 12.2894 14.147V23.4375H7.92282Z"/><path d="M0.716992 23.4375V7.11712H5.08355V23.4375H0.716992Z"/><path d="M2.8836 0C1.29377 0 0.0351562 1.25862 0.0351562 2.81532C0.0351562 4.33891 1.29377 5.63064 2.8836 5.63064C4.47343 5.63064 5.76516 4.33891 5.76516 2.81532C5.76516 1.25862 4.47343 0 2.8836 0Z"/><path d="M32.5389 23.9044C30.6837 23.9044 29.0359 22.7191 28.446 20.9601L23.8037 7.11712H28.3561L32.2027 19.9967C32.2529 20.1646 32.4073 20.2797 32.5825 20.2797C32.7578 20.2797 32.9122 20.1646 32.9624 19.9967L36.809 7.11712H41.3614L36.719 20.9601C36.1292 22.7191 34.4814 23.9044 32.6262 23.9044H32.5389Z"/></svg>';
  document.querySelectorAll('[data-lockup]').forEach(function (el) {
    var sz = el.getAttribute('data-lockup') || '1.5';
    el.classList.add('lockup');
    el.style.fontSize = sz + 'cqw';
    el.innerHTML = '<span style="display:inline-flex;width:1.4em;height:1.4em">' + MARK +
      '</span><span style="height:1em;display:inline-flex;align-items:center">' + WORD + '</span>';
  });
})();
