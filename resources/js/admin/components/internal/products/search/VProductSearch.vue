<!-- `v-product-search`, ported from resources/views/admin/components/products/search.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VProductSearch',
    props: {
        endpoint: { type: String, default: null },
        addedProductIds: {
            type: Array,
            default: []                    
        },

        queryParams: {
            type: Object,
            default: () => ({})
        },
    },

    data() {
        return {
            searchTerm: '',

            searchedProducts: [],

            isSearching: false,
        }
    },

    computed: {
        filteredSearchedProducts() {
            return this.searchedProducts.filter(product => ! this.addedProductIds.includes(product.id));
        }
    },

    watch: {
        searchTerm: function(newVal, oldVal) {
            this.search();
        }
    },

    methods: {
        openDrawer() {
            this.$refs.searchProductDrawer.open();
        },

        search() {
            if (this.searchTerm.length <= 1 && !(this.endpoint && /^\d$/.test(this.searchTerm))) {
                this.searchedProducts = [];

                return;
            }

            this.isSearching = true;

            let self = this;

            this.$axios.get(this.endpoint || $route('admin.catalog.products.search'), {
                    params: {
                        ...{query: this.searchTerm},
                        ...this.queryParams
                    }
                })
                .then(function(response) {
                    self.isSearching = false;

                    self.searchedProducts = response.data.data;
                })
                .catch(function (error) {
                });
        },

        addSelected() {
            let selectedProducts = this.searchedProducts.filter(product => product.selected);

            this.$emit('onProductAdded', selectedProducts);

            this.$refs.searchProductDrawer.close();
        },

        totalQty(product) {
            let qty = 0;

            product.inventories.forEach(function (inventory) {
                qty += inventory.qty;
            });

            return qty;
        }
    }
})
</script>

<template>
            <!-- Search Drawer -->
            <Drawer ref="searchProductDrawer" @close="searchTerm = ''; searchedProducts = [];" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #header>
                    <div class="grid gap-3">
                        <div class="flex items-center justify-between">
                            <p class="text-xl font-medium dark:text-white">
                                {{ $t('admin::app.components.products.search.title') }}
    </p>

                            <div
                                class="primary-button ltr:mr-11 rtl:ml-11"
                                @click="addSelected"
                            >
                                {{ $t('admin::app.components.products.search.add-btn') }}
    </div>
                        </div>

                        <div class="relative w-full">
                            <input
                                type="text"
                                class="block w-full rounded-lg border bg-white py-1.5 leading-6 text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 ltr:pl-3 ltr:pr-10 rtl:pl-10 rtl:pr-3"
                                placeholder="Search by name"
                                v-model.lazy="searchTerm"
                                v-debounce="500"
                            />

                            <template v-if="isSearching">
                                <img
                                    class="absolute top-2.5 h-5 w-5 animate-spin ltr:right-3 rtl:left-3"
                                    :src="$asset('images/spinner.svg')"
                                />
                            </template>

                            <template v-else>
                                <span class="icon-search pointer-events-none absolute top-1.5 flex items-center text-2xl ltr:right-3 rtl:left-3"></span>
                            </template>
                        </div>
                    </div>
                </template><template #content>
                    <div
                        class="grid"
                        v-if="filteredSearchedProducts.length"
                    >
                        <div
                            class="flex justify-between gap-2.5 border-b border-slate-300 px-4 py-6 dark:border-gray-800"
                            v-for="product in filteredSearchedProducts"
                        >
                            <!-- Information -->
                            <div class="flex gap-2.5">
                                <!-- Checkbox -->
                                <div class="">
                                    <input
                                        type="checkbox"
                                        class="peer sr-only"
                                        :id="'searched-product' + product.id"
                                        v-model="product.selected"
                                    />

                                    <label
                                        class="icon-uncheckbox peer-checked:icon-checked cursor-pointer text-2xl peer-checked:text-blue-600"
                                        :for="'searched-product' + product.id"
                                    >
                                    </label>
                                </div>

                                <!-- Image -->
                                <div
                                    class="relative h-15 max-h-15 w-full max-w-15 overflow-hidden rounded-sm"
                                    :class="{'border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert': ! product.images.length}"
                                >
                                    <template v-if="! product.images.length">
                                        <img :src="$asset('images/product-placeholders/front.svg')">

                                        <p class="absolute bottom-1.5 w-full text-center text-[6px] font-semibold text-gray-400">
                                            {{ $t('admin::app.components.products.search.product-image') }}
    </p>
                                    </template>

                                    <template v-else>
                                        <img :src="product.images[0].url">
                                    </template>
                                </div>

                                <!-- Details -->
                                <div class="grid place-content-start gap-1.5">
                                    <p class="text-base font-semibold text-gray-800 dark:text-white">
                                        {{ product.name }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ ($t('admin::app.components.products.search.sku')).replace(':sku', product.sku) }}
                                    </p>
                                </div>
                            </div>

                            <!-- Actions -->
                            <div v-if="!endpoint" class="grid place-content-start gap-1 text-right">
                                <p class="font-semibold text-gray-800 dark:text-white">
                                    {{ product.formatted_price }}
                                </p>

                                <p class="text-green-600">
                                    {{ ($t('admin::app.components.products.search.qty')).replace(':qty', totalQty(product)) }}
                                </p>
                            </div>
                        </div>
                    </div>

                    <!-- For Empty Variations -->
                    <div
                        class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10"
                        v-else
                    >
                        <!-- Placeholder Image -->
                        <img
                            :src="$asset('images/icon-add-product.svg')"
                            class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                        />

                        <!-- Add Variants Information -->
                        <div class="flex flex-col items-center gap-1.5">
                            <p class="text-base font-semibold text-gray-400">
                                {{ $t('admin::app.components.products.search.empty-title') }}
    </p>

                            <p class="text-gray-400">
                                {{ $t('admin::app.components.products.search.empty-info') }}
    </p>
                        </div>
                    </div>
                </template>
                <!-- Drawer Header -->

                <!-- Drawer Content -->

            </Drawer>    
</template>
