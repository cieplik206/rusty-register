<!-- `v-configuration-search`, ported from resources/views/admin/configuration/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VConfigurationSearch',
    data() {
        return {
            isDropdownOpen: false,

            isLoading: false,

            searchTerm: '',

            searchedResults: [],
        };
    },

    watch: {
        searchTerm(newVal, oldVal) {
            this.search();
        },
    },

    created() {
        window.addEventListener('click', this.handleFocusOut);
    },

    beforeDestroy() {
        window.removeEventListener('click', this.handleFocusOut);
    },

    methods: {
        search() {
            if (this.searchTerm.length <= 1) {
                this.searchedResults = [];

                this.isDropdownOpen = false;

                return;
            }

            this.isDropdownOpen = true;

            this.isLoading = true;

            this.$axios.get(`${$route('admin.configuration.search')}`, {
                    params: {query: this.searchTerm}
                })
                .then((response) => {
                    this.searchedResults = response.data;

                    this.isLoading = false;
                })
                .catch((error) => {});
        },

        handleFocusOut(e) {
            if (! this.$el.contains(e.target)) {
                this.isDropdownOpen = false;
            }
        },
    },
})
</script>

<template>
                <div class="relative flex w-131.25 max-w-131.25 items-center max-lg:w-100 ltr:ml-2.5 rtl:mr-2.5">
                    <i class="icon-search absolute top-1.5 flex items-center text-2xl ltr:left-3 rtl:right-3"></i>

                    <input
                        type="text"
                        class="peer block w-full rounded-lg border bg-white px-10 py-1.5 leading-6 text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                        :class="{'border-gray-400': isDropdownOpen}"
                        :placeholder="$t('admin::app.configuration.index.search')"
                        v-model.lazy="searchTerm"
                        @click="searchTerm.length >= 2 ? isDropdownOpen = true : {}"
                        v-debounce="500"
                    >

                    <div
                        class="absolute top-10 z-20 w-full rounded-lg border bg-white shadow-[0px_0px_0px_0px_rgba(0,0,0,0.10),0px_1px_3px_0px_rgba(0,0,0,0.10),0px_5px_5px_0px_rgba(0,0,0,0.09),0px_12px_7px_0px_rgba(0,0,0,0.05),0px_22px_9px_0px_rgba(0,0,0,0.01),0px_34px_9px_0px_rgba(0,0,0,0.00)] dark:border-gray-800 dark:bg-gray-900"
                        v-if="isDropdownOpen"
                    >
                        <template v-if="isLoading">
                            <Shimmer name="header.mega-search.categories" />
    </template>

                        <template v-else>
                            <div class="grid max-h-100 overflow-y-auto">
                                <a
                                    :href="category.url"
                                    class="cursor-pointer border-b p-4 text-sm font-semibold text-gray-600 last:border-b-0 hover:bg-gray-100 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                    v-for="category in searchedResults.data"
                                >
                                    {{ category.title }}
                                </a>

                                <div
                                    class="p-4 text-sm font-semibold text-gray-600 dark:text-gray-300"
                                    v-if="searchedResults.data.length === 0"
                                >
                                    {{ $t('admin::app.configuration.index.no-result-found') }}
    </div>
                            </div>
                        </template>
                    </div>
                </div>
</template>
