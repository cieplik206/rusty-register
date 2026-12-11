<!-- `v-product-categories`, ported from resources/views/admin/catalog/products/edit/categories.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VProductCategories',
    data() {
        return {
            isLoading: true,

            categories: [],
        }
    },

    mounted() {
        this.get();
    },

    methods: {
        get() {
            axios.get(`${$route('admin.catalog.categories.tree')}`, { // Update this line
                    params: {
                        channel: `${$props().currentChannel?.code}`,
                    }
                })
                .then(response => {
                    this.isLoading = false;

                    this.categories = response.data.data;
                }).catch(error => {
                    console.log(error);
                });
        }
    }
})
</script>

<template>
            <div>
                <template v-if="isLoading">
                    <Shimmer name="tree" />
    </template>

                <template v-else>
                    <TreeView input-type="checkbox" selection-type="individual" name-field="categories" id-field="id" value-field="id" searchable="true" :search-placeholder="$t('admin::app.catalog.products.edit.categories.search')" :items="categories" :value="JSON.stringify($list($map($page.props.product?.categories, { attribute: 'id' })))" :fallback-locale="$config('app.fallback_locale')" />
    </template>
            </div>
</template>
