<!-- `v-create-order`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'
import VBookingProductOptions from './VBookingProductOptions.vue'
import VCartAddresses from './VCartAddresses.vue'
import VCartItems from './VCartItems.vue'
import VCartPaymentMethods from './VCartPaymentMethods.vue'
import VCartShippingMethods from './VCartShippingMethods.vue'
import VCartSummary from './VCartSummary.vue'
import VCompareItems from './VCompareItems.vue'
import VPreviousCartItems from './VPreviousCartItems.vue'
import VProductBundleOptions from './VProductBundleOptions.vue'
import VProductConfigurableOptions from './VProductConfigurableOptions.vue'
import VProductDownloadableOptions from './VProductDownloadableOptions.vue'
import VProductGroupedOptions from './VProductGroupedOptions.vue'
import VRecentOrderItems from './VRecentOrderItems.vue'
import VSimpleProductCustomizableOptions from './VSimpleProductCustomizableOptions.vue'
import VVirtualProductCustomizableOptions from './VVirtualProductCustomizableOptions.vue'
import VWishlistItems from './VWishlistItems.vue'

export default defineComponent({
    name: 'VCreateOrder',
    components: { VBookingProductOptions, VCartAddresses, VCartItems, VCartPaymentMethods, VCartShippingMethods, VCartSummary, VCompareItems, VPreviousCartItems, VProductBundleOptions, VProductConfigurableOptions, VProductDownloadableOptions, VProductGroupedOptions, VRecentOrderItems, VSimpleProductCustomizableOptions, VVirtualProductCustomizableOptions, VWishlistItems },

    data() {
        return {
            cart: ($props().cart),

            selectedProductOptions: null,

            currentStep: 'address',

            isAddingToCart: false,

            shippingMethods: null,

            paymentMethods: null,

            canPlaceOrder: false,
        };
    },

    methods: {
        setCart(cart) {
            /**
             * Belt-and-braces: only accept cart-shaped payloads. Cart
             * endpoints return `{ message }` on failure; ignoring those
             * keeps the render from crashing if a child component ever
             * emits one upward by accident.
             */
            if (cart && cart.items !== undefined) {
                this.cart = cart;
            }
        },

        getCart() {
            this.$axios.get(`${$route('admin.sales.cart.index', $props().cart?.id)}`)
                .then(response => {
                    this.cart = response.data.data;
                })
                .catch(error => {
                    window.location.href = `${$route('admin.sales.orders.index')}`;
                });
        },

        configureAddToCart(params) {
            this.selectedProductOptions = params;

            if (
                params.product.is_options_required
                && ! params.additional?.attributes
            ) {
                this.$refs.productConfigurationDrawer.open();

                return;
            }

            this.addToCart(params);
        },

        addToCart(params) {
            let formData = {};

            if (params.additional?.attributes) {
                formData = {
                    product_id: params.product.id,

                    quantity: params.qty ?? 1,

                    ...params.additional,
                };
            } else {
                formData = new FormData(this.$refs.addToCartForm);

                formData.append('product_id', this.selectedProductOptions.product.id);

                formData.append('quantity', this.selectedProductOptions.qty ?? 1);

                this.$refs.productConfigurationDrawer.close();
            }

            this.isAddingToCart = true;

            this.$axios.post(`${$route('admin.sales.cart.items.store', $props().cart?.id)}`, formData)
                .then(response => {
                    this.isAddingToCart = false;

                    /**
                     * storeItem() returns { data: CartResource, message }
                     * on success and only { message } on failure. Treat
                     * a payload without a cart-shaped body as an error so
                     * the Vue render doesn't get poisoned with the error
                     * message object.
                     */
                    const payload = response.data.data;

                    if (payload && payload.items !== undefined) {
                        this.cart = payload;

                        this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });
                    } else {
                        this.$emitter.emit('add-flash', {
                            type: 'error',
                            message: payload?.message || response.data.message || 'Unable to add the product to the cart.',
                        });
                    }
                })
                .catch(error => {
                    this.isAddingToCart = false;

                    this.$emitter.emit('add-flash', {
                        type: 'error',
                        message: error.response?.data?.message || 'Unable to add the product to the cart.',
                    });
                });
        },

        stepReset() {
            this.currentStep = 'address';
        },

        stepForward(step) {
            this.currentStep = step;

            if (step == 'review') {
                this.canPlaceOrder = true;

                this.scrollToCurrentStep();

                return;
            }

            this.canPlaceOrder = false;

            if (this.currentStep == 'shipping') {
                this.shippingMethods = null;
            } else if (this.currentStep == 'payment') {
                this.paymentMethods = null;
            }
        },

        stepProcessed(data) {
            if (this.currentStep == 'shipping') {
                this.shippingMethods = data;
            } else if (this.currentStep == 'payment') {
                this.paymentMethods = data;
            }

            this.scrollToCurrentStep();

            this.getCart();
        },

        scrollToCurrentStep() {
            let container = document.getElementById(this.currentStep + '-step-container');

            if (! container) {
                return;
            }

            container.scrollIntoView({
                behavior: 'smooth',
                block: 'end'
            });
        },
    }
})
</script>

<template>
                <div class="mt-3.5 flex gap-2.5 wrap-anywhere max-xl:flex-wrap">
                    <!-- Left Component -->

                    <div
                        class="flex flex-1 flex-col gap-2 overflow-y-auto max-xl:flex-auto"
                        id="steps-container"
                    >
                        <!-- Cart Items Component -->

    <!-- Vue JS Component -->
    <v-cart-items
        :cart="cart"
        :is-adding-to-cart="isAddingToCart"
        @add-to-cart="configureAddToCart($event); stepReset()"
        @remove-from-cart="setCart($event); stepReset()"
        @cart-item-updated="setCart($event); stepReset()"
     />

                        <!-- Included Addresses Blade File -->
                        <template v-if="cart.items_count && ['address', 'shipping', 'payment', 'review'].includes(currentStep)">

    <!-- Vue JS Component -->
    <v-cart-addresses
        :cart="cart"
        :current-step="currentStep"
        @processing="stepForward"
        @processed="stepProcessed"
     />

                        </template>

                        <!-- Included Shipping Methods Blade File -->
                        <template v-if="cart.have_stockable_items && ['shipping', 'payment', 'review'].includes(currentStep)">

    <v-cart-shipping-methods
        :methods="shippingMethods"
        @processing="stepForward"
        @processed="stepProcessed"
     />

                        </template>

                        <!-- Included Payment Methods Blade File -->
                        <template v-if="['payment', 'review'].includes(currentStep)">

    <v-cart-payment-methods
        :methods="paymentMethods"
        @processing="stepForward"
        @processed="stepProcessed"
     />

                        </template>

                        <!-- Included Payment Methods Blade File -->
                        <template v-if="['review'].includes(currentStep)">

    <v-cart-summary
        :cart="cart"
        @coupon-applied="setCart"
        @coupon-removed="setCart"
     />

                        </template>

                        <!-- Product Option Form -->
                        <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                            <form
                                @submit="handleSubmit($event, addToCart)"
                                ref="addToCartForm"
                            >
                                <Drawer ref="productConfigurationDrawer" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #header>
                                        <div class="flex items-center justify-between">
                                            <p class="text-xl font-medium dark:text-white">
                                                {{ $t('admin::app.sales.orders.create.configuration') }}
    </p>

                                            <button class="primary-button ltr:mr-11 rtl:ml-11">
                                                {{ $t('admin::app.sales.orders.create.add-to-cart') }}
    </button>
                                        </div>
                                    </template><template #content>

                                        <!-- Included Simple Product Configuration Blade File -->
                                        <template v-if="selectedProductOptions.product.type == 'simple'">

    <v-simple-product-customizable-options
        :errors="errors"
        :product-options="selectedProductOptions"
     />

                                        </template>

                                        <!-- Included Configurable Product Configuration Blade File -->
                                        <template v-if="selectedProductOptions.product.type == 'configurable'">

    <v-product-configurable-options
        :errors="errors"
        :product-options="selectedProductOptions"
     />

                                        </template>

                                        <!-- Included Bundle Product Configuration Blade File -->
                                        <template v-if="selectedProductOptions.product.type == 'bundle'">

    <v-product-bundle-options
        :errors="errors"
        :product-options="selectedProductOptions"
     />

                                        </template>

                                        <!-- Included Grouped Product Configuration Blade File -->
                                        <template v-if="selectedProductOptions.product.type == 'grouped'">

    <v-product-grouped-options
        :errors="errors"
        :product-options="selectedProductOptions"
     />

                                        </template>

                                        <!-- Included Downloadable Product Configuration Blade File -->
                                        <template v-if="selectedProductOptions.product.type == 'downloadable'">

    <v-product-downloadable-options
        :errors="errors"
        :product-options="selectedProductOptions"
     />

                                        </template>

                                        <!-- Included Virtual Product Configuration Blade File -->
                                        <template v-if="selectedProductOptions.product.type == 'virtual'">

    <v-virtual-product-customizable-options
        :errors="errors"
        :product-options="selectedProductOptions"
     />

                                        </template>

                                        <!-- Included Booking Product Configuration Blade File -->
                                        <template v-if="selectedProductOptions.product.type == 'booking'">

    <v-booking-product-options
        :errors="errors"
        :product-options="selectedProductOptions"
     />

                                        </template>

                                    </template>
                                    <!-- Drawer Header -->

                                    <!-- Drawer Content -->

                                </Drawer>
    </form>
                        </AdminForm>
    </div>

                    <!-- Right Component -->

                    <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
                        <!-- Cart Items Component -->

    <!-- Vue JS Component -->
    <v-previous-cart-items
        :cart="cart"
        @add-to-cart="configureAddToCart($event); stepReset()"
     />

                        <!-- Wishlist Items Component -->

    <!-- Vue JS Component -->
    <v-wishlist-items
        :cart="cart"
        @add-to-cart="configureAddToCart($event); stepReset()"
     />

                        <!-- Compare Items Component -->

    <!-- Vue JS Component -->
    <v-compare-items
        :cart="cart"
        @add-to-cart="configureAddToCart($event); stepReset()"
     />

                        <!-- Recent Order Items Component -->

    <!-- Vue JS Component -->
    <v-recent-order-items
        :cart="cart"
        @add-to-cart="configureAddToCart($event); stepReset()"
     />

                    </div>

                </div>
</template>
