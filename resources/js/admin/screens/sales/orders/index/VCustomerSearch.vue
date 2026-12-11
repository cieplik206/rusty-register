<!-- `v-customer-search`, ported from resources/views/admin/sales/orders/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'
import VCreateCustomerForm from '../../../customers/customers/index/create/VCreateCustomerForm.vue'

export default defineComponent({
    name: 'VCustomerSearch',
    components: { VCreateCustomerForm },

    data() {
        return {
            searchTerm: '',

            searchedCustomers: [],

            isSearching: false,
        }
    },

    watch: {
        searchTerm: function(newVal, oldVal) {
            this.search();
        }
    },

    methods: {
        openDrawer() {
            this.$refs.searchCustomerDrawer.open();
        },

        search() {
            if (this.searchTerm.length <= 1) {
                this.searchedCustomers = [];

                return;
            }

            this.isSearching = true;

            let self = this;

            this.$axios.get(`${$route('admin.customers.customers.search')}`, {
                    params: {
                        query: this.searchTerm,
                    }
                })
                .then(function(response) {
                    self.isSearching = false;

                    self.searchedCustomers = response.data.data;
                })
                .catch(function (error) {
                });
        },

        createCart(customer) {
            this.$axios.post(`${$route('admin.sales.cart.store')}`, {customer_id: customer.id})
                .then(function(response) {
                    window.location.href = response.data.redirect_url;
                })
                .catch(function (error) {
                    this.$emitter.emit('add-flash', { type: 'error', message: error.response.data.message });
                });
        },
    }
})
</script>

<template>
                <div class="">
                    <!-- Search Drawer -->
                    <Drawer ref="searchCustomerDrawer" @close="searchTerm = ''; searchedCustomers = [];" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #header>
                            <div class="grid gap-3">
                                <p class="py-2 text-xl font-medium dark:text-white">
                                    {{ $t('admin::app.sales.orders.index.search-customer.title') }}
    </p>

                                <div class="relative w-full">
                                    <input
                                        type="text"
                                        class="block w-full rounded-lg border bg-white py-1.5 leading-6 text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 ltr:pl-3 ltr:pr-10 rtl:pl-10 rtl:pr-3"
                                        :placeholder="$t('admin::app.sales.orders.index.search-customer.search-by')"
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
                                class="grid max-h-100 overflow-y-auto"
                                v-if="searchedCustomers.length"
                            >
                                <div
                                    class="grid cursor-pointer place-content-start gap-1.5 border-b border-slate-300 p-4 last:border-b-0 hover:bg-gray-100 dark:border-gray-800 dark:hover:bg-gray-950"
                                    v-for="customer in searchedCustomers"
                                    @click="createCart(customer)"
                                >
                                    <p class="text-base font-semibold text-gray-600 dark:text-gray-300">
                                        {{ customer.first_name + ' ' + customer.last_name }}
                                    </p>

                                    <p class="text-gray-500">
                                        {{ customer.email }}
                                    </p>
                                </div>
                            </div>

                            <!-- For Empty Variations -->
                            <div
                                class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10"
                                v-else
                            >
                                <!-- Placeholder Image -->
                                <img
                                    :src="$asset('images/empty-placeholders/customers.svg')"
                                    class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                                />

                                <!-- Add Variants Information -->
                                <div class="flex flex-col items-center gap-1.5">
                                    <p class="text-base font-semibold text-gray-400">
                                        {{ $t('admin::app.sales.orders.index.search-customer.empty-title') }}
    </p>

                                    <p class="text-gray-400">
                                        {{ $t('admin::app.sales.orders.index.search-customer.empty-info') }}
    </p>

                                    <button
                                        class="secondary-button"
                                        @click="$refs.searchCustomerDrawer.close(); $refs.createCustomerComponent.openModal()"
                                    >
                                        {{ $t('admin::app.sales.orders.index.search-customer.create-btn') }}
    </button>
                                </div>
                            </div>
                        </template>
                        <!-- Drawer Header -->

                        <!-- Drawer Content -->

                    </Drawer>
                    <v-create-customer-form
                        ref="createCustomerComponent"
                        @customer-created="createCart"
                    ></v-create-customer-form>
                </div>
</template>
