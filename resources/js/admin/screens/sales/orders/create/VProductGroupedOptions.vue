<!-- `v-product-grouped-options`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VProductGroupedOptions',
    props: ['errors', 'productOptions'],

    data: function() {
        return {
            associatedProducts: [],

            isLoading: false,
        }
    },

    mounted() {
        this.getOptions();
    },

    methods: {
        getOptions() {
            this.isLoading = true;

            this.$axios.get(`${$route('admin.catalog.products.grouped.options', ':replace')}`.replace(':replace', this.productOptions.product.id))
                .then(response => {
                    this.associatedProducts = response.data.data;

                    this.isLoading = false;
                })
                .catch(error => {});
        },
    }
})
</script>

<template>
            <div class="grid gap-5 p-4">
                <div
                    class="flex items-center justify-between gap-2"
                    v-for="product in associatedProducts"
                >
                    <div class="grid gap-1.5">
                        <p class="text-sm font-medium dark:text-white">
                            {{ $t('admin::app.sales.orders.create.types.grouped.name') }}
    </p>

                        <p class="text-sm text-[#6E6E6E] dark:text-gray-300">
                            {{ product.name + ' + ' + product.formatted_price }}
                        </p>
                    </div>

                    <QuantityChanger :name="'qty[' + product.id + ']'" :value="product.qty" class="w-max gap-x-4 rounded-l px-4 py-1" @change="updateItem($event)" />
    </div>
            </div>
</template>
