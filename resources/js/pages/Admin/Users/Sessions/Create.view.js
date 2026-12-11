// The own scripts of resources/views/admin/users/sessions/create.html, run once as the page ran them.
function switchVisibility() {
    let passwordField = document.getElementById("password");
    let visibilityIcon = document.getElementById("visibilityIcon");

    passwordField.type = passwordField.type === "password" ? "text" : "password";
    visibilityIcon.classList.toggle("icon-view-close");
}

// Blade declared these globally: the view's components and its `onclick` attributes call them by name.
Object.assign(window, { switchVisibility })
