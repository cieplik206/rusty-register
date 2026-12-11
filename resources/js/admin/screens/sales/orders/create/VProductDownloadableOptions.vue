<!-- `v-product-downloadable-options`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VProductDownloadableOptions',
    props: ['errors', 'productOptions'],

    data: function() {
        return {
            links: [],

            isLoading: false,
        }
    },

    mounted() {
        this.getOptions();
    },

    methods: {
        getOptions() {
            this.isLoading = true;

            this.$axios.get(`${$route('admin.catalog.products.downloadable.options', ':replace')}`.replace(':replace', this.productOptions.product.id))
                .then(response => {
                    this.links = response.data.data;

                    this.isLoading = false;
                })
                .catch(error => {});
        },
    }
})
</script>

<template>
            <FormField class="p-4">
                <FormLabel class="mt-0! dark:text-white">
                    {{ $t('admin::app.sales.orders.create.types.downloadable.title') }}
    </FormLabel>
                <div class="grid gap-2">
                    <!-- Links -->
                    <div
                        class="flex select-none items-center gap-x-4"
                        v-for="(link, index) in links"
                    >
                        <FormControl type="checkbox" name="links[]" :for="'links[' + index + ']'" :id="'links[' + index + ']'" :value="link.id" rules="required" :label="$t('admin::app.sales.orders.create.types.downloadable.title')" />
                        <label
                            class="cursor-pointer text-sm text-[#6E6E6E] dark:text-gray-300"
                            :for="'links[' + index + ']'"
                        >
                            {{ link.title + ' + ' + link.formatted_price }}
                        </label>
                    </div>
                </div>

                <FormError name="links[]" />
    </FormField>    
</template>
