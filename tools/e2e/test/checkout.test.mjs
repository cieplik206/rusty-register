import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { setImmediate as flush } from 'node:timers/promises';

function component(file, name) {
    const html = readFileSync(new URL('../../../resources/views/shop/checkout/onepage/' + file + '.html', import.meta.url), 'utf8');
    const script = html.match(/<script type="module">([\s\S]*?)<\/script>/)[1];
    let definition;
    runInNewContext(script.replace(/{{ (.*?) }}/g, (_, tag) => tag.replaceAll('"', '')), {
        app: { component(key, value) { if (key === name) definition = value; } },
        document: { getElementById: () => null }, window: { innerWidth: 1200 },
    });
    return { ...definition.data?.(), ...definition.methods };
}

function checkout() {
    const parent = component('index', 'v-checkout');
    const payment = component('payment', 'v-payment-methods');
    const summary = Promise.withResolvers();
    const save = Promise.withResolvers();
    const orders = [];
    const errors = [];
    let writes = 0;
    let reads = 0;
    const axios = {
        get() { reads++; return summary.promise; },
        post(url, body) {
            if (url.includes('orders.store')) {
                orders.push(body.quote_version);
                return new Promise(() => {});
            }
            writes++;
            return save.promise;
        },
    };
    Object.assign(parent, { $axios: axios, $emitter: { emit(_, event) { errors.push(event.message); } }, cart: { quote_version: 'A' }, currentStep: 'payment' });
    Object.assign(payment, {
        $axios: axios, $emitter: parent.$emitter,
        $emit(event, ...args) {
            const handler = { failed: 'saveFailed', processing: 'stepForward', processed: 'stepProcessed', 'payment-method-selected': 'setSelectedPaymentMethod' };
            parent[handler[event]](...args);
        },
    });
    parent.getCart();
    payment.store({ method: 'test' });
    return { parent, payment, errors, writes: () => writes, save, summary, orders, reads: () => reads };
}

for (const timing of ['pending', 'saved', 'late summary']) {
    test('payment review / ' + timing, async () => {
        const { parent, save, summary, orders, reads } = checkout();
        if (timing !== 'pending') {
            save.resolve({ data: { cart: { quote_version: 'B', payment_method: 'test', charge_is_current: true, delivery_complete: true } } });
            await flush();
        }
        if (timing === 'late summary') {
            summary.resolve({ data: { data: { quote_version: 'A' } } });
            await flush();
        }
        const enabled = parent.canPlaceOrder;
        parent.placeOrder();
        parent.placeOrder();
        assert.deepEqual(orders, timing === 'pending' ? [] : ['B']);
        assert.equal(enabled, timing !== 'pending');
        assert.equal(reads(), 1);
    });
}

for (const failure of [422, 409, 'timeout', 'incomplete']) {
    test('payment failure keeps the old review invalid / ' + failure, async () => {
        const { parent, payment, errors, writes, save, orders } = checkout();
        payment.store({ method: 'second' });
        assert.equal(writes(), 1);
        if (failure === 'incomplete') save.resolve({ data: {} });
        else if (failure === 'timeout') save.reject(new Error('timeout'));
        else save.reject({ response: { status: failure, data: { message: 'Rejected' } } });
        await flush();
        parent.placeOrder();
        assert.equal(parent.currentStep, 'payment');
        assert.equal(parent.canPlaceOrder, false);
        assert.equal(parent.saving, false);
        assert.ok(errors[0]);
        assert.deepEqual(orders, []);
        payment.store({ method: 'second' });
        assert.equal(writes(), 2);
    });
}

test('returning to address invalidates the saved payment review', async () => {
    const { parent, save, orders } = checkout();
    save.resolve({ data: { cart: { quote_version: 'B', payment_method: 'test', charge_is_current: true, delivery_complete: true } } });
    await flush();
    assert.equal(parent.canPlaceOrder, true);
    parent.stepForward('address');
    parent.placeOrder();
    assert.deepEqual(orders, []);
    assert.equal(parent.selectedPaymentMethod, null);
});
