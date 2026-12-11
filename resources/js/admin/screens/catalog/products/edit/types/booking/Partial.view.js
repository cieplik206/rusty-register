// The own scripts of resources/views/admin/catalog/products/edit/types/booking.html, run once as the page ran them.
defineRule('required_if', (value, { condition = true } = {}) => {
    if (condition) {
        if (
            value === null
            || value === undefined
            || value === ''
        ) {
            return false;
        }
    }

    return true;
});

defineRule('after', (value, [target]) => {
    if (! value || ! target) {
        return false;
    }

    return new Date(value) > new Date(target);
});

defineRule('after_or_equal', (value, [target]) => {
    if (! value || ! target) {
        return true;
    }

    return new Date(value) >= new Date(target);
});
