<!-- `v-mega-search`, ported from resources/views/admin/components/layouts/header/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route, $t } from '@admin/runtime'

export default defineComponent({
    name: 'VMegaSearch',
    data() {
        return {
            activeTab: 'products',

            isDropdownOpen: false,

            tabs: {
                products: {
                    key: 'products',
                    title: `${$t('admin::app.components.layouts.header.mega-search.products')}`,
                    is_active: true,
                    endpoint: `${$route('admin.catalog.products.search')}`
                },

                orders: {
                    key: 'orders',
                    title: `${$t('admin::app.components.layouts.header.mega-search.orders')}`,
                    endpoint: `${$route('admin.sales.orders.search')}`
                },

                categories: {
                    key: 'categories',
                    title: `${$t('admin::app.components.layouts.header.mega-search.categories')}`,
                    endpoint: `${$route('admin.catalog.categories.search')}`
                },

                customers: {
                    key: 'customers',
                    title: `${$t('admin::app.components.layouts.header.mega-search.customers')}`,
                    endpoint: `${$route('admin.customers.customers.search')}`
                }
            },

            isLoading: false,

            searchTerm: '',

            hasChosenTab: false,

            searchId: 0,

            searchedResults: {
                products: { data: [] },
                orders: { data: [] },
                categories: { data: [] },
                customers: { data: [] }
            },
        }
    },

    watch: {
        searchTerm: function(newVal, oldVal) {
            this.hasChosenTab = false;

            this.search();
        }
    },

    created() {
        window.addEventListener('click', this.handleFocusOut);
    },

    beforeDestroy() {
        window.removeEventListener('click', this.handleFocusOut);
    },

    methods: {
        /**
         * Search the tab on screen, and move to one that has something when it does not. The length is tested
         * with a greater-than, since a less-than in this script reads as a tag to anything stripping them.
         */
        async search() {
            const isLongEnough = this.searchTerm.length > 1;

            if (! isLongEnough) {
                this.resetResults();

                this.isDropdownOpen = false;

                return;
            }

            this.isDropdownOpen = true;

            this.isLoading = true;

            const searchId = ++this.searchId;

            const results = await this.fetchResults(this.activeTab);

            if (searchId !== this.searchId) {
                return;
            }

            this.searchedResults[this.activeTab] = results;

            if (
                ! this.hasChosenTab
                && ! results.data.length
            ) {
                await this.showFirstTabWithResults(searchId);
            }

            if (searchId === this.searchId) {
                this.isLoading = false;
            }
        },

        /**
         * Move to the first tab that has something to show for the term, or back to the first tab when none
         * has, rather than leaving the reader on whichever one the previous term opened.
         */
        async showFirstTabWithResults(searchId) {
            for (const key of Object.keys(this.tabs)) {
                if (key === this.activeTab) {
                    continue;
                }

                const results = await this.fetchResults(key);

                if (searchId !== this.searchId) {
                    return;
                }

                this.searchedResults[key] = results;

                if (results.data.length) {
                    this.activeTab = key;

                    return;
                }
            }

            this.activeTab = Object.keys(this.tabs)[0];
        },

        /**
         * Show a tab because the user asked for it, and keep them on it.
         */
        chooseTab(key) {
            this.activeTab = key;

            this.hasChosenTab = true;

            this.search();
        },

        /**
         * Ask one tab's endpoint what it has for the term.
         */
        fetchResults(tab) {
            return this.$axios.get(this.tabs[tab].endpoint, {
                    params: {query: this.searchTerm}
                })
                .then(response => ({...response.data, data: response.data?.data ?? []}))
                .catch(() => ({data: []}));
        },

        /**
         * Forget what every tab was showing.
         */
        resetResults() {
            Object.keys(this.tabs).forEach(key => this.searchedResults[key] = {data: []});
        },

        /**
         * Close the dropdown when a click lands outside the search.
         */
        handleFocusOut(e) {
            if (! this.$el.contains(e.target)) {
                this.isDropdownOpen = false;
            }
        },
    }
})
</script>

<template>
            <div class="relative flex w-50 items-center sm:w-75 md:w-100 lg:w-131.25 xl:max-w-131.25 ltr:ml-2 rtl:mr-2 sm:ltr:ml-2.5 sm:rtl:mr-2.5">
                <i class="icon-search absolute top-1.5 flex items-center text-xl ltr:left-2 rtl:right-2 sm:text-2xl sm:ltr:left-3 sm:rtl:right-3"></i>

                <input
                    type="text"
                    class="peer block w-full rounded-lg border bg-white px-8 py-1.5 text-sm leading-6 text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400 sm:px-10 sm:text-base ltr:pr-16 rtl:pl-16 sm:ltr:pr-20 sm:rtl:pl-20"
                    :class="{'border-gray-400': isDropdownOpen}"
                    :placeholder="$t('admin::app.components.layouts.header.mega-search.title')"
                    v-model.lazy="searchTerm"
                    @click="searchTerm.length >= 2 ? isDropdownOpen = true : {}"
                    v-debounce="500"
                >

                <kbd
                    v-show="! isDropdownOpen"
                    class="pointer-events-none absolute top-1/2 flex -translate-y-1/2 animate-pulse items-center gap-0.5 rounded-sm border border-violet-300 bg-violet-50 px-2 py-1 font-sans text-[11px] font-semibold leading-none text-violet-700 dark:border-violet-500/40 dark:bg-violet-500/10 dark:text-violet-300 ltr:right-2 rtl:left-2 sm:ltr:right-3 sm:rtl:left-3"
                >
                    {{ $t('admin::app.components.layouts.header.mega-search.shortcut') }}
    </kbd>

                <div
                    class="absolute top-8 z-20 w-full rounded-lg border bg-white shadow-[0px_0px_0px_0px_rgba(0,0,0,0.10),0px_1px_3px_0px_rgba(0,0,0,0.10),0px_5px_5px_0px_rgba(0,0,0,0.09),0px_12px_7px_0px_rgba(0,0,0,0.05),0px_22px_9px_0px_rgba(0,0,0,0.01),0px_34px_9px_0px_rgba(0,0,0,0.00)] dark:border-gray-800 dark:bg-gray-900 sm:top-10"
                    v-if="isDropdownOpen"
                >
                    <!-- Search Tabs -->
                    <div class="flex border-b text-xs text-gray-600 dark:border-gray-800 dark:text-gray-300 sm:text-sm">
                        <div
                            class="cursor-pointer p-2 hover:bg-gray-100 dark:hover:bg-gray-950 sm:p-4"
                            :class="{ 'border-b-2 border-blue-600': activeTab == tab.key }"
                            v-for="tab in tabs"
                            @click="chooseTab(tab.key)"
                        >
                            {{ tab.title }}
                        </div>
                    </div>

                    <!-- Searched Results -->
                    <template v-if="activeTab == 'products'">
                        <template v-if="isLoading">
                            <Shimmer name="header.mega-search.products" />
    </template>

                        <template v-else>
                            <div class="grid max-h-75 overflow-y-auto sm:max-h-100">
                                <a
                                    :href="`${$route('admin.catalog.products.edit', ':id')}`.replace(':id', product.id)"
                                    class="flex cursor-pointer justify-between gap-2 border-b border-slate-300 p-3 last:border-b-0 hover:bg-gray-100 dark:border-gray-800 dark:hover:bg-gray-950 sm:gap-2.5 sm:p-4"
                                    v-for="product in searchedResults.products.data"
                                >
                                    <!-- Left Information -->
                                    <div class="flex gap-2 sm:gap-2.5">
                                        <!-- Image -->
                                        <div
                                            class="relative h-10 max-h-10 w-full max-w-10 overflow-hidden rounded-sm sm:h-15 sm:max-h-15 sm:max-w-15"
                                            :class="{'overflow-hidden rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert': ! product.images.length}"
                                        >
                                            <template v-if="! product.images.length">
                                                <img
                                                    :src="$asset('images/product-placeholders/front.svg')"
                                                    class="h-full w-full object-cover"
                                                >

                                                <p class="absolute bottom-0.5 w-full text-center text-[4px] font-semibold text-gray-400 sm:bottom-1.5 sm:text-[6px]">
                                                    {{ $t('admin::app.catalog.products.edit.types.grouped.image-placeholder') }}
    </p>
                                            </template>

                                            <template v-else>
                                                <img
                                                    :src="product.images[0].url"
                                                    class="h-full w-full object-cover"
                                                >
                                            </template>
                                        </div>

                                        <!-- Details -->
                                        <div class="grid place-content-start gap-1 sm:gap-1.5">
                                            <p class="text-sm font-semibold text-gray-600 dark:text-gray-300 sm:text-base">
                                                {{ product.name }}
                                            </p>

                                            <p class="text-xs text-gray-500 sm:text-sm">
                                                {{ ($t('admin::app.components.layouts.header.mega-search.sku')).replace(':sku', product.sku) }}
                                            </p>
                                        </div>
                                    </div>

                                    <!-- Right Information -->
                                    <div class="grid place-content-center gap-1 text-right">
                                        <p class="text-sm font-semibold text-gray-600 dark:text-gray-300 sm:text-base">
                                            {{ product.formatted_price }}
                                        </p>
                                    </div>
                                </a>
                            </div>

                            <div class="flex border-t p-2 dark:border-gray-800 sm:p-3">
                                <a
                                    :href="`${$route('admin.catalog.products.index')}?search=:query`.replace(':query', searchTerm)"
                                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                                    v-if="searchedResults.products.data.length"
                                >
                                    {{ ($t('admin::app.components.layouts.header.mega-search.explore-all-matching-products')).replace(':query', searchTerm).replace(':count', searchedResults.products.meta.total) }}
                                </a>

                                <a
                                    :href="$route('admin.catalog.products.index')"
                                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                                    v-else
                                >
                                    {{ $t('admin::app.components.layouts.header.mega-search.explore-all-products') }}
    </a>
                            </div>
                        </template>
                    </template>

                    <template v-if="activeTab == 'orders'">
                        <template v-if="isLoading">
                            <Shimmer name="header.mega-search.orders" />
    </template>

                        <template v-else>
                            <div class="grid max-h-75 overflow-y-auto sm:max-h-100">
                                <a
                                    :href="`${$route('admin.sales.orders.view', ':id')}`.replace(':id', order.id)"
                                    class="grid cursor-pointer place-content-start gap-1 border-b border-slate-300 p-3 last:border-b-0 hover:bg-gray-100 dark:border-gray-800 dark:hover:bg-gray-950 sm:gap-1.5 sm:p-4"
                                    v-for="order in searchedResults.orders.data"
                                >
                                    <p class="text-sm font-semibold text-gray-600 dark:text-gray-300 sm:text-base">
                                        #{{ order.increment_id }}
                                    </p>

                                    <p class="text-xs text-gray-500 dark:text-gray-300 sm:text-sm">
                                        {{ order.formatted_created_at + ', ' + order.status_label + ', ' + order.customer_full_name }}
                                    </p>
                                </a>
                            </div>

                            <div class="flex border-t p-2 dark:border-gray-800 sm:p-3">
                                <a
                                    :href="`${$route('admin.sales.orders.index')}?search=:query`.replace(':query', searchTerm)"
                                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                                    v-if="searchedResults.orders.data.length"
                                >
                                    {{ ($t('admin::app.components.layouts.header.mega-search.explore-all-matching-orders')).replace(':query', searchTerm).replace(':count', searchedResults.orders.total) }}
                                </a>

                                <a
                                    :href="$route('admin.sales.orders.index')"
                                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                                    v-else
                                >
                                    {{ $t('admin::app.components.layouts.header.mega-search.explore-all-orders') }}
    </a>
                            </div>
                        </template>
                    </template>

                    <template v-if="activeTab == 'categories'">
                        <template v-if="isLoading">
                            <Shimmer name="header.mega-search.categories" />
    </template>

                        <template v-else>
                            <div class="grid max-h-75 overflow-y-auto sm:max-h-100">
                                <a
                                    :href="`${$route('admin.catalog.categories.edit', ':id')}`.replace(':id', category.id)"
                                    class="cursor-pointer border-b p-3 text-xs font-semibold text-gray-600 last:border-b-0 hover:bg-gray-100 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950 sm:p-4 sm:text-sm"
                                    v-for="category in searchedResults.categories.data"
                                >
                                    {{ category.name }}
                                </a>
                            </div>

                            <div class="flex border-t p-2 dark:border-gray-800 sm:p-3">
                                <a
                                    :href="`${$route('admin.catalog.categories.index')}?search=:query`.replace(':query', searchTerm)"
                                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                                    v-if="searchedResults.categories.data.length"
                                >
                                    {{ ($t('admin::app.components.layouts.header.mega-search.explore-all-matching-categories')).replace(':query', searchTerm).replace(':count', searchedResults.categories.total) }}
                                </a>

                                <a
                                    :href="$route('admin.catalog.categories.index')"
                                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                                    v-else
                                >
                                    {{ $t('admin::app.components.layouts.header.mega-search.explore-all-categories') }}
    </a>
                            </div>
                        </template>
                    </template>

                    <template v-if="activeTab == 'customers'">
                        <template v-if="isLoading">
                            <Shimmer name="header.mega-search.customers" />
    </template>

                        <template v-else>
                            <div class="grid max-h-75 overflow-y-auto sm:max-h-100">
                                <a
                                    :href="`${$route('admin.customers.customers.view', ':id')}`.replace(':id', customer.id)"
                                    class="grid cursor-pointer place-content-start gap-1 border-b border-slate-300 p-3 last:border-b-0 hover:bg-gray-100 dark:border-gray-800 dark:hover:bg-gray-950 sm:gap-1.5 sm:p-4"
                                    v-for="customer in searchedResults.customers.data"
                                >
                                    <p class="text-sm font-semibold text-gray-600 dark:text-gray-300 sm:text-base">
                                        {{ customer.first_name + ' ' + customer.last_name }}
                                    </p>

                                    <p class="text-xs text-gray-500 sm:text-sm">
                                        {{ customer.email }}
                                    </p>
                                </a>
                            </div>

                            <div class="flex border-t p-2 dark:border-gray-800 sm:p-3">
                                <a
                                    :href="`${$route('admin.customers.customers.index')}?search=:query`.replace(':query', searchTerm)"
                                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                                    v-if="searchedResults.customers.data.length"
                                >
                                    {{ ($t('admin::app.components.layouts.header.mega-search.explore-all-matching-customers')).replace(':query', searchTerm).replace(':count', searchedResults.customers.total) }}
                                </a>

                                <a
                                    :href="$route('admin.customers.customers.index')"
                                    class="cursor-pointer text-xs font-semibold text-blue-600 transition-all hover:underline"
                                    v-else
                                >
                                    {{ $t('admin::app.components.layouts.header.mega-search.explore-all-customers') }}
    </a>
                            </div>
                        </template>
                    </template>
                </div>
            </div>
</template>
