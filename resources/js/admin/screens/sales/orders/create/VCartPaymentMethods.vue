<!-- `v-cart-payment-methods`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCartPaymentMethods',
    props: {
        methods: {
            type: Object,
            required: true,
            default: () => null,
        },
    },

    emits: ['processing', 'processed'],

    methods: {
        store(selectedMethod) {
            this.$emit('processing', 'review');

            this.$axios.post(`${$route('admin.sales.cart.payment_methods.store', $props().cart?.id)}`, {
                    payment: selectedMethod
                })
                .then(response => {
                    this.$emit('processed', response.data.cart);
                })
                .catch(error => {
                    this.$emit('processing', 'payment');

                    if (error.response.data.redirect_url) {
                        window.location.href = error.response.data.redirect_url;
                    }
                });
        },
    },
})
</script>

<template>
            <div
                class="box-shadow rounded-sm bg-white dark:bg-gray-900"
                id="payment-step-container"
            >
                <div class="flex items-center border-b p-4 dark:border-gray-800">
                    <p class="text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.sales.orders.create.cart.payment.title') }}
    </p>
                </div>

                <!-- Payment Cards -->
                <template v-if="! methods">
                    <!-- Payment Method Shimmer Effect -->
                    <Shimmer name="sales.orders.create.cart.payment" />
    </template>

                <template v-else>
                    <div class="grid">

                        <label
                            class="flex cursor-pointer items-center gap-2 border-b p-4 transition-all hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950"
                            v-for="payment in methods"
                            :for="payment.method"
                        >
                            <FormControl type="radio" name="payment_method" :id="payment.method" :for="payment.method" :value="payment.method" @change="store(payment)" />
                            <p class="text-base font-medium text-gray-600 dark:text-gray-300">
                                {{ payment.method_title }}
                            </p>
                        </label>

                    </div>
                </template>
            </div>
</template>
