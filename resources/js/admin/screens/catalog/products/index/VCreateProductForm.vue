<!-- `v-create-product-form`, ported from resources/views/admin/catalog/products/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateProductForm',
    data() {
        return {
            attributes: [],

            superAttributes: {},

            isLoading: false,
        };
    },

    methods: {
        create(params, { resetForm, resetField, setErrors }) {
            this.isLoading = true;

            this.attributes.forEach(attribute => {
                params.super_attributes ||= {};

                params.super_attributes[attribute.code] = this.superAttributes[attribute.code];
            });

            this.$axios.post(`${$route('admin.catalog.products.store')}`, params)
                .then((response) => {
                    this.isLoading = false;

                    if (response.data.data.redirect_url) {
                        window.location.href = response.data.data.redirect_url;
                    } else {
                        this.attributes = response.data.data.attributes;

                        this.setSuperAttributes();
                    }
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        removeOption(option) {
            this.attributes.forEach(attribute => {
                attribute.options = attribute.options.filter(item => item.id != option.id);
            });

            this.attributes = this.attributes.filter(attribute => attribute.options.length > 0);

            this.setSuperAttributes();
        },

        setSuperAttributes() {
            this.superAttributes = {};

            this.attributes.forEach(attribute => {
                this.superAttributes[attribute.code] = [];

                attribute.options.forEach(option => {
                    this.superAttributes[attribute.code].push(option.id);
                });
            });
        }
    }
})
</script>

<template>
                <div>
                    <!-- Product Create Button -->
                    <template v-if="$can('catalog.products.create')">
    <button
                            type="button"
                            class="primary-button"
                            @click="$refs.productCreateModal.toggle()"
                        >
                            {{ $t('admin::app.catalog.products.index.create-btn') }}
    </button>
                    </template>
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                        <form @submit="handleSubmit($event, create)">
                            <!-- Customer Create Modal -->
                            <Dialog ref="productCreateModal"><template #header>
                                    <p
                                        class="text-lg font-bold text-gray-800 dark:text-white"
                                        v-if="! attributes.length"
                                    >
                                        {{ $t('admin::app.catalog.products.index.create.title') }}
    </p>

                                    <p
                                        class="text-lg font-bold text-gray-800 dark:text-white"
                                        v-else
                                    >
                                        {{ $t('admin::app.catalog.products.index.create.configurable-attributes') }}
    </p>
                                </template><template #content>
                                    <div v-show="! attributes.length">

                                        <!-- Product Type -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.index.create.type') }}
    </FormLabel>
                                            <FormControl type="select" name="type" rules="required" :label="$t('admin::app.catalog.products.index.create.type')">
                                                <template v-for="([key, type], idx1) in $entries($config('product_types'))" :key="idx1">
    <option :value="key">
                                                        {{ $t(type?.['name']) }}
    </option>
                                                </template>
    </FormControl>
                                            <FormError control-name="type" />
    </FormField>
                                        <!-- Attribute Family Id -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.index.create.family') }}
    </FormLabel>
                                            <FormControl type="select" name="attribute_family_id" rules="required" :label="$t('admin::app.catalog.products.index.create.family')">
                                                <template v-for="(family, idx1) in $values($page.props.families)" :key="idx1">
    <option
                                                        :value="family?.id"

                                                    >
                                                        {{ family?.name }}
                                                    </option>
                                                </template>
    </FormControl>
                                            <FormError control-name="attribute_family_id" />
    </FormField>
                                        <!-- SKU -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.index.create.sku') }}
    </FormLabel>
                                            <FormControl type="text" name="sku" :rules="{ required: true, regex: /^[a-zA-Z0-9]+(?:-[a-zA-Z0-9]+)*$/ }" :label="$t('admin::app.catalog.products.index.create.sku')" />
                                            <FormError control-name="sku" />
    </FormField>

                                    </div>

                                    <div v-show="attributes.length">

                                        <div
                                            class="mb-2.5"
                                            v-for="attribute in attributes"
                                        >
                                            <label
                                                class="block text-xs font-medium leading-6 text-gray-800 dark:text-white"
                                                v-text="attribute.name"
                                            >
                                            </label>

                                            <div class="flex min-h-9.5 flex-wrap gap-1 rounded-md border p-1.5 dark:border-gray-800">
                                                <p
                                                    class="flex items-center rounded-sm bg-gray-600 px-2 py-1 font-semibold text-white"
                                                    v-for="option in attribute.options"
                                                >
                                                    {{ option.name }}

                                                    <span
                                                        class="icon-cross cursor-pointer text-lg text-white ltr:ml-1.5 rtl:mr-1.5"
                                                        @click="removeOption(option)"
                                                    >
                                                    </span>
                                                </p>
                                            </div>
                                        </div>

                                    </div>
                                </template><template #footer>
                                    <div class="flex items-center gap-x-2.5">
                                        <!-- Back Button -->
                                        <Button button-type="button" class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800" :title="$t('admin::app.catalog.products.index.create.back-btn')" v-if="attributes.length" @click="attributes = []" />
                                        <!-- Save Button -->
                                        <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.products.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </div>
                                </template>
                                <!-- Modal Header -->

                                <!-- Modal Content -->

                                <!-- Modal Footer -->

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
