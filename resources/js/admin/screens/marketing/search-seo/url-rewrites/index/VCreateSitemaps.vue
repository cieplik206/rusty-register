<!-- `v-create-sitemaps`, ported from resources/views/admin/marketing/search-seo/url-rewrites/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateSitemaps',
    data() {
        return {
            selectedSitemap: 0,

            isLoading: false,
        }
    },

    computed: {
        gridsCount() {
            let count = this.$refs.datagrid.available.columns.length;

            if (this.$refs.datagrid.available.actions.length) {
                ++count;
            }

            if (this.$refs.datagrid.available.massActions.length) {
                ++count;
            }

            return count;
        },
    },

    methods: {
        updateOrCreate(params, { resetForm, setErrors }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.sitemapCreateForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.marketing.search_seo.url_rewrites.update')}` : `${$route('admin.marketing.search_seo.url_rewrites.store')}`, formData )
                .then((response) => {
                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$refs.sitemap.toggle();

                    this.$refs.datagrid.get();

                    resetForm();

                    this.isLoading = false;
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        editModal(values) {
            this.$refs.sitemap.toggle();

            this.$refs.modalForm.setValues(values);
        },
    },
})
</script>

<template>
                <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                    <p class="text-xl font-bold text-gray-800 dark:text-white">
                        {{ $t('admin::app.marketing.search-seo.url-rewrites.index.title') }}
    </p>

                    <!-- Create Button -->
                    <template v-if="$can('marketing.search_seo.url_rewrites.create')">
    <div
                            class="primary-button"
                            @click="selectedSitemap=0; $refs.sitemap.toggle()"
                        >
                            {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create-btn') }}
    </div>
                    </template>
    </div>

                <DataTable :src="$route('admin.marketing.search_seo.url_rewrites.index')" ref="datagrid" :shimmer-columns="8" :shimmer-mass-action="true">
                    <template #body="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.body" :columns="8" :massAction="true" />
    </template>

                        <template v-else>
                            <div
                                v-for="record in available.records"
                                class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                    :style="`grid-template-columns: repeat(${gridsCount}, minmax(0, 1fr))`"
                            >
                                <!-- Mass Actions -->
                                <p v-if="available.massActions.length">
                                    <label :for="`mass_action_select_record_${record[available.meta.primary_column]}`">
                                        <input
                                            type="checkbox"
                                            class="peer hidden"
                                            :name="`mass_action_select_record_${record[available.meta.primary_column]}`"
                                            :value="record[available.meta.primary_column]"
                                            :id="`mass_action_select_record_${record[available.meta.primary_column]}`"
                                            v-model="applied.massActions.indices"
                                        >

                                        <span class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600">
                                        </span>
                                    </label>
                                </p>

                                <!-- Id -->
                                <p class="wrap-break-word">
                                    {{ record.id }}
                                </p>

                                <!-- For -->
                                <p class="wrap-break-word">
                                    {{ record.entity_type }}
                                </p>

                                <!-- Request Path -->
                                <p class="wrap-break-word">
                                    {{ record.request_path }}
                                </p>

                                <!-- Target Path -->
                                <p class="wrap-break-word">
                                    {{ record.target_path }}
                                </p>

                                <!-- Redirect Type -->
                                <p class="wrap-break-word">
                                    {{ record.redirect_type }}
                                </p>

                                <!-- Locale -->
                                <p class="wrap-break-word">
                                    {{ record.locale }}
                                </p>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$can('marketing.search_seo.url_rewrites.edit')">
    <a @click="selectedSitemap=1; editModal(record)">
                                            <span
                                                :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$can('marketing.search_seo.url_rewrites.delete')">
    <a @click="performAction(record.actions.find(action => action.index === 'delete'))">
                                            <span
                                                :class="record.actions.find(action => action.index === 'delete')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
    </div>
                            </div>
                        </template>
                    </template>
                </DataTable>

                <!-- Model Form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                    <!-- Create Sitemap form -->
                    <form
                        @submit="handleSubmit($event, updateOrCreate)"
                        ref="sitemapCreateForm"
                    >
                        <Dialog ref="sitemap"><template #header>
                                <!-- Create Modal title -->
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-if="selectedSitemap"
                                >
                                    {{ $t('admin::app.marketing.search-seo.url-rewrites.index.edit.title') }}
    </p>

                                <!-- Edit Modal title -->
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-else
                                >
                                    {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.title') }}
    </p>
                            </template><template #content>
                                <!-- ID -->
                                <FormControl type="hidden" name="id" />
                                <!-- Entity Type -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.for') }}
    </FormLabel>
                                    <FormControl type="select" name="entity_type" rules="required" :label="$t('admin::app.marketing.search-seo.url-rewrites.index.create.for')">
                                        <option value="product">
                                            {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.product') }}
    </option>

                                        <option value="category">
                                            {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.category') }}
    </option>

                                        <option value="cms_page">
                                            {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.cms-page') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="entity_type" />
    </FormField>
                                <!-- Request Path -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.request-path') }}
    </FormLabel>
                                    <FormControl type="text" name="request_path" rules="required" :label="$t('admin::app.marketing.search-seo.url-rewrites.index.create.request-path')" :placeholder="$t('admin::app.marketing.search-seo.url-rewrites.index.create.request-path')">
                                    </FormControl>
                                    <FormError control-name="request_path" />
    </FormField>
                                <!-- Target Path -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.target-path') }}
    </FormLabel>
                                    <FormControl type="text" name="target_path" rules="required" :label="$t('admin::app.marketing.search-seo.url-rewrites.index.create.target-path')" :placeholder="$t('admin::app.marketing.search-seo.url-rewrites.index.create.target-path')">
                                    </FormControl>
                                    <FormError control-name="target_path" />
    </FormField>
                                <!-- Redirect Type -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.redirect-type') }}
    </FormLabel>
                                    <FormControl type="select" name="redirect_type" rules="required" :label="$t('admin::app.marketing.search-seo.url-rewrites.index.create.redirect-type')">
                                        <option value="302">
                                            {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.temporary-redirect') }}
    </option>

                                        <option value="301">
                                            {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.permanent-redirect') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="redirect_type" />
    </FormField>
                                <!-- Locales -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.url-rewrites.index.create.locale') }}
    </FormLabel>
                                    <FormControl type="select" name="locale" rules="required" :label="$t('admin::app.marketing.search-seo.url-rewrites.index.create.locale')">
                                        <template v-for="(locale, idx1) in $values($core.getAllLocales())" :key="idx1">
    <option
                                                :value="locale?.code"

                                            >
                                                {{ locale?.name }}
                                            </option>
                                        </template>
    </FormControl>
                                    <FormError control-name="locale" />
    </FormField>
    </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="submit" class="primary-button" :title="$t('admin::app.marketing.search-seo.url-rewrites.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
