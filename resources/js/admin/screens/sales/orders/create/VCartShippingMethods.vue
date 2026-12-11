<!-- `v-cart-shipping-methods`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCartShippingMethods',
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
            this.$emit('processing', 'payment');

            this.$axios.post(`${$route('admin.sales.cart.shipping_methods.store', $props().cart?.id)}`, {    
                    shipping_method: selectedMethod,
                })
                .then(response => {
                    if (response.data.redirect_url) {
                        window.location.href = response.data.redirect_url;
                    } else {
                        this.$emit('processed', response.data.payment_methods);
                    }
                })
                .catch(error => {
                    this.$emit('processing', 'shipping');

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
                id="shipping-step-container"
            >
                <div class="flex items-center border-b p-4 dark:border-gray-800">
                    <p class="text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.sales.orders.create.cart.shipping.title') }}
    </p>
                </div>

                <!-- Shipping Cards -->
                <div class="grid">
                    <template v-if="! methods">
                        <!-- Shipping Method Shimmer Effect -->
                        <Shimmer name="sales.orders.create.cart.shipping" />
    </template>

                    <template v-else>
                        <template v-for="method in methods">

                            <label
                                class="grid cursor-pointer gap-4 border-b p-4 transition-all hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950"
                                v-for="rate in method.rates"
                                :for="rate.method"
                            >
                                <div class="flex justify-between gap-4">
                                    <div class="flex items-center gap-2">
                                        <FormControl type="radio" name="shipping_method" :id="rate.method" :for="rate.method" :value="rate.method" @change="store(rate.method)" />
                                        <p class="text-base font-medium text-gray-600 dark:text-gray-200">
                                            {{ rate.method_title }}
                                        </p>
                                    </div>

                                    <p class="text-base text-blue-600">
                                        {{ rate.base_formatted_price }}
                                    </p>
                                </div>

                                <p class="text-base text-gray-600 dark:text-gray-400">
                                    {{ rate.method_description }}
                                </p>
                            </label>

                        </template>
                    </template>
                </div>
            </div>
</template>
