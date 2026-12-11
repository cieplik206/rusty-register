// The own scripts of resources/views/admin/catalog/products/edit/customizable-options.html, run once as the page ran them.
/**
 * Build the id of a new row from the prefix, skipping any id a row still carries after others were removed.
 */
function newCustomizableRowId(prefix, rows) {
    let count = rows.length;

    while (rows.some((row) => row.id === prefix + count)) {
        count++;
    }

    return prefix + count;
}

// Blade declared these globally: the view's components and its `onclick` attributes call them by name.
Object.assign(window, { newCustomizableRowId })
