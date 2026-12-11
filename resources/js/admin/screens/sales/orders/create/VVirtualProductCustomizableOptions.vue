<!-- `v-virtual-product-customizable-options`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'
import VVirtualProductCustomizableOptionItem from './VVirtualProductCustomizableOptionItem.vue'

export default defineComponent({
    name: 'VVirtualProductCustomizableOptions',
    components: { VVirtualProductCustomizableOptionItem },

    props: ['errors', 'productOptions'],

    data: function() {
        return {
            isLoading: false,

            initialPrice: 0,

            options: [],

            prices: [],
        }
    },

    computed: {
        formattedTotalPrice: function() {
            let totalPrice = parseFloat(this.initialPrice);

            for (let price of this.prices) {
                totalPrice += parseFloat(price.price);
            }

            return this.$admin.formatPrice(totalPrice);
        }
    },

    mounted() {
        this.getCustomizableOptions();
    },

    methods: {
        getCustomizableOptions() {
            this.isLoading = true;

            this.$axios.get(`${$route('admin.catalog.products.virtual.customizable_options', ':replace')}`.replace(':replace', this.productOptions.product.id))
                .then(response => {
                    this.initialPrice = response.data.meta.initial_price;

                    this.options = response.data.data.map((option) => {
                        if (! this.canHaveMultiplePriceOptions(option.type)) {
                            return {
                                id: option.id,
                                label: option.label,
                                type: option.type,
                                is_required: option.is_required,
                                max_characters: option.max_characters,
                                supported_file_extensions: option.supported_file_extensions,
                                customizable_option_prices: option.customizable_option_prices,
                                price_id: option.customizable_option_prices[0].id,
                                price: option.customizable_option_prices[0].price,
                            };
                        }

                        return {
                            id: option.id,
                            label: option.label,
                            type: option.type,
                            is_required: option.is_required,
                            max_characters: option.max_characters,
                            supported_file_extensions: option.supported_file_extensions,
                            customizable_option_prices: option.customizable_option_prices,
                            price: 0,
                        };
                    });

                    this.prices = this.options.map((option) => {
                        return {
                            option_id: option.id,
                            price: 0,
                        };
                    });

                    this.isLoading = false;
                })
                .catch(error => {});
        },

        priceUpdated({ option, totalPrice }) {
            let price = this.prices.find(price => price.option_id === option.id);

            price.price = totalPrice;
        },

        canHaveMultiplePriceOptions(type) {
            return ['checkbox', 'radio', 'select', 'multiselect'].includes(type);
        },
    }
})
</script>

<template>
            <div class="">
                <v-virtual-product-customizable-option-item
                    :key="index"
                    :option="option"
                    v-for="(option, index) in options"
                    @priceUpdated="priceUpdated"
                 />

                <div class="p-4">
                    <div class="my-5 flex items-center justify-between">
                        <p class="text-sm dark:text-white">
                            {{ $t('admin::app.sales.orders.create.types.virtual.total-amount') }}
    </p>

                        <p class="text-lg font-medium dark:text-white">
                            {{ formattedTotalPrice }}
                        </p>
                    </div>
                </div>
            </div>
</template>
