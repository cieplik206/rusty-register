<!-- `v-cart-summary`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $csrf, $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCartSummary',
    props: ['cart'],

    data() {
        return {
            displayTax: {
                prices: `${$core.getConfigData('sales.taxes.shopping_cart.display_prices')}`,

                subtotal: `${$core.getConfigData('sales.taxes.shopping_cart.display_subtotal')}`,

                shipping: `${$core.getConfigData('sales.taxes.shopping_cart.display_shipping_amount')}`,
            },

            isLoading: false,

            isPlacingOrder: false,
        }
    },

    methods: {
        applyCoupon(params, { resetForm }) {
            this.isLoading = true;

            this.$axios.post(`${$route('admin.sales.cart.store_coupon', $props().cart?.id)}`, params)
                .then((response) => {
                    this.isLoading = false;

                    this.$emit('coupon-applied', response.data.data);

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$refs.couponModel.toggle();

                    resetForm();
                })
                .catch((error) => {
                    this.isLoading = false;

                    this.$refs.couponModel.toggle();

                    if ([400, 422].includes(error.response.request.status)) {
                        this.$emitter.emit('add-flash', { type: 'warning', message: error.response.data.message });

                        resetForm();

                        return;
                    }

                    this.$emitter.emit('add-flash', { type: 'error', message: error.response.data.message });
                });
        },

        destroyCoupon() {
            this.$axios.delete(`${$route('admin.sales.cart.remove_coupon', $props().cart?.id)}`, {
                    '_token': `${$csrf()}`
                })
                .then((response) => {
                    this.$emit('coupon-removed', response.data.data);

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });
                })
                .catch(error => console.log(error));
        },

        placeOrder() {
            this.isPlacingOrder = true;

            this.$axios.post(`${$route('admin.sales.orders.store', $props().cart?.id)}`)
                .then(response => {
                    if (response.data.data.redirect) {
                        window.location.href = response.data.data.redirect_url;
                    } else {
                        window.location.href = `${$route('shop.checkout.onepage.success')}`;
                    }

                    this.isPlacingOrder = false;
                })
                .catch(error => {
                    this.isPlacingOrder = false

                    this.$emitter.emit('add-flash', { type: 'error', message: error.response.data.message });
                });
        }
    }
})
</script>

<template>
            <div
                class="box-shadow rounded-sm bg-white dark:bg-gray-900"
                id="review-step-container"
            >
                <div class="flex items-center border-b p-4 dark:border-gray-800">
                    <p class="text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.sales.orders.create.cart.summary.title') }}
    </p>
                </div>

                <!-- Cart Totals -->
                <div class="grid w-full justify-end gap-2.5 border-b p-4 dark:border-gray-800">
                    <div class="grid gap-4">
                        <!-- Sub Total -->

                        <template v-if="displayTax.subtotal == 'including_tax'">
                            <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.create.cart.summary.sub-total') }}
    </p>

                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ cart.formatted_sub_total_incl_tax }}
                                </p>
                            </div>
                        </template>

                        <template v-else-if="displayTax.subtotal == 'both'">
                            <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.create.cart.summary.sub-total-excl-tax') }}
    </p>

                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ cart.formatted_sub_total }}
                                </p>
                            </div>

                            <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.create.cart.summary.sub-total-incl-tax') }}
    </p>

                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ cart.formatted_sub_total_incl_tax }}
                                </p>
                            </div>
                        </template>

                        <template v-else>
                            <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.create.cart.summary.sub-total') }}
    </p>

                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ cart.formatted_sub_total }}
                                </p>
                            </div>
                        </template>

                        <!-- Taxes -->

                        <div
                            class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right"
                            v-for="(amount, index) in cart.tax_amounts"
                            v-if="parseFloat(cart.tax_total)"
                        >
                            <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.create.cart.summary.tax') }} ({{ index }})
                            </p>

                            <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                {{ amount }}
                            </p>
                        </div>

                        <!-- Shipping Rates -->

                        <template v-if="displayTax.shipping == 'including_tax'">
                            <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.create.cart.summary.shipping-amount') }}
    </p>

                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ cart.formatted_shipping_amount_incl_tax }}
                                </p>
                            </div>
                        </template>

                        <template v-else-if="displayTax.shipping == 'both'">
                            <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.create.cart.summary.shipping-amount-excl-tax') }}
    </p>

                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ cart.formatted_shipping_amount }}
                                </p>
                            </div>

                            <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.create.cart.summary.shipping-amount-incl-tax') }}
    </p>

                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ cart.formatted_shipping_amount_incl_tax }}
                                </p>
                            </div>
                        </template>

                        <template v-else>
                            <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.create.cart.summary.shipping-amount') }}
    </p>

                                <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                    {{ cart.formatted_shipping_amount }}
                                </p>
                            </div>
                        </template>

                        <!-- Discount -->

                        <div
                            class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right"
                            v-if="parseFloat(cart.discount_amount)"
                        >
                            <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.create.cart.summary.discount-amount') }}
    </p>

                            <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                {{ cart.formatted_discount_amount }}
                            </p>
                        </div>

                        <!-- Discount -->

                        <div class="row grid grid-cols-2 grid-rows-1 justify-items-end gap-4 text-right">
                            <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.create.cart.summary.apply-coupon') }}
    </p>

                            <template v-if="cart.coupon_code">
                                <p class="flex items-center gap-1 text-base font-medium text-green-600">
                                    {{ cart.coupon_code }}

                                    <span
                                        class="icon-cancel cursor-pointer text-2xl"
                                        @click="destroyCoupon"
                                    >
                                    </span>
                                </p>
                            </template>

                            <template v-else>
                                <p class="text-base font-medium text-gray-600">
                                    <span
                                        class="cursor-pointer text-blue-600"
                                        @click="$refs.couponModel.open()"
                                    >
                                        {{ $t('admin::app.sales.orders.create.cart.summary.apply-coupon') }}
    </span>
                                </p>
                            </template>
                        </div>

                        <!-- Cart Grand Total -->

                        <div class="row grid grid-cols-2 grid-rows-1 justify-between gap-4 text-right">
                            <p class="text-lg font-semibold dark:text-white">
                                {{ $t('admin::app.sales.orders.create.cart.summary.grand-total') }}
    </p>

                            <p class="text-lg font-semibold dark:text-white">
                                {{ cart.formatted_grand_total }}
                            </p>
                        </div>

                    </div>
                </div>

                <div class="flex w-full justify-end p-4">
                    <Button type="button" class="primary-button w-max px-11 py-3" :title="$t('shop::app.checkout.onepage.summary.place-order')" :disabled="isPlacingOrder" :loading="isPlacingOrder" @click="placeOrder" />
    </div>

                <!-- Apply Coupon Form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                    <!-- Apply coupon form -->
                    <form @submit="handleSubmit($event, applyCoupon)">

                        <!-- Apply coupon modal -->
                        <Dialog ref="couponModel" :slot-attrs="{ 'header': { 'class': 'dark:text-white' } }"><template #header>
                                {{ $t('admin::app.sales.orders.create.cart.summary.apply-coupon') }}
    </template><template #content>
                                <FormField class="mb-0!">
                                    <FormControl type="text" name="code" rules="required" :placeholder="$t('admin::app.sales.orders.create.cart.summary.enter-your-code')" />
                                    <FormError control-name="code" />
    </FormField>
    </template><template #footer>
                                <!-- Save Button -->
                                <Button class="primary-button" :title="$t('admin::app.sales.orders.create.cart.summary.apply-coupon')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>

                    </form>
                </AdminForm>
    </div>
</template>
