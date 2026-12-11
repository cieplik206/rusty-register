<!-- `v-product-bundle-options`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'
import VProductBundleOptionItem from './VProductBundleOptionItem.vue'

export default defineComponent({
    name: 'VProductBundleOptions',
    components: { VProductBundleOptionItem },

    props: ['errors', 'productOptions'],

    data: function() {
        return {
            config: [],

            isLoading: false,

            bundleOptions: [],

            options: [],
        }
    },

    computed: {
        formattedTotalPrice: function() {
            var total = 0;

            for (var key in this.options) {
                for (var key1 in this.options[key].products) {
                    if (! this.options[key].products[key1].is_default)
                        continue;

                    total += this.options[key].products[key1].qty * this.options[key].products[key1].price.final.price;
                }
            }

            return this.$admin.formatPrice(total);
        }
    },

    mounted() {
        this.getOptions();
    },

    methods: {
        getOptions() {
            this.isLoading = true;

            this.$axios.get(`${$route('admin.catalog.products.bundle.options', ':replace')}`.replace(':replace', this.productOptions.product.id))
                .then(response => {
                    this.config = response.data.data;

                    for (var key in this.config.options) {
                        this.options.push(this.config.options[key]);
                    }

                    this.isLoading = false;
                })
                .catch(error => {});
        },

        productSelected: function(option, value) {
            var selectedProductIds = Array.isArray(value) ? value : [value];

            for (var key in option.products) {
                option.products[key].is_default = selectedProductIds.indexOf(option.products[key].id) > -1 ? 1 : 0;
            }
        }
    }
})
</script>

<template>
            <div class="">
                <v-product-bundle-option-item
                    v-for="(option, index) in options"
                    :option="option"
                    :errors="errors"
                    :key="index"
                    @onProductSelected="productSelected(option, $event)"
                 />

                <div class="p-4">
                    <div class="my-5 flex items-center justify-between">
                        <p class="text-sm dark:text-white">
                            {{ $t('admin::app.sales.orders.create.types.bundle.total-amount') }}
    </p>

                        <p class="text-lg font-medium dark:text-white">
                            {{ formattedTotalPrice }}
                        </p>
                    </div>

                    <ul class="grid gap-2.5 text-base">
                        <li v-for="option in options">
                            <span class="mb-1.5 inline-block dark:text-white">
                                {{ option.label }}
                            </span>

                            <template v-for="product in option.products">
                                <div
                                    class="text-[#6E6E6E] dark:text-gray-300"
                                    :key="product.id"
                                    v-if="product.is_default"
                                >
                                    {{ product.qty + ' x ' + product.name }}
                                </div>
                            </template>
                        </li>
                    </ul>
                </div>
            </div>
</template>
