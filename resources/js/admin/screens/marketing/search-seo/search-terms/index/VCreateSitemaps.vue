<!-- `v-create-sitemaps`, ported from resources/views/admin/marketing/search-seo/search-terms/index.html -->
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

            this.$axios.post(params.id ? `${$route('admin.marketing.search_seo.search_terms.update')}` : `${$route('admin.marketing.search_seo.search_terms.store')}`, formData )
                .then((response) => {
                    this.isLoading = false;

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$refs.sitemap.toggle();

                    this.$refs.datagrid.get();

                    resetForm();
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
                        {{ $t('admin::app.marketing.search-seo.search-terms.index.title') }}
    </p>

                    <!-- Create Button -->
                    <template v-if="$can('marketing.search_seo.search_terms.create')">
    <div
                            class="primary-button"
                            @click="selectedSitemap=0; $refs.sitemap.toggle()"
                        >
                            {{ $t('admin::app.marketing.search-seo.search-terms.index.create-btn') }}
    </div>
                    </template>
    </div>

                <DataTable :src="$route('admin.marketing.search_seo.search_terms.index')" ref="datagrid" :shimmer-columns="9" :shimmer-mass-action="true">
                    <template #body="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.body" :columns="9" :massAction="true" />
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
                                            :id="`mass_action_select_record_${record[available.meta.primary_column]}`"
                                            class="peer hidden"
                                            :name="`mass_action_select_record_${record[available.meta.primary_column]}`"
                                            :value="record[available.meta.primary_column]"
                                            v-model="applied.massActions.indices"
                                        >

                                        <span class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600">
                                        </span>
                                    </label>
                                </p>

                                <!-- Id -->
                                <p>{{ record.id }}</p>

                                <!-- Search Query -->
                                <p>{{ record.term }}</p>

                                <!-- Search Results -->
                                <p>{{ record.results }}</p>

                                <!-- Uses -->
                                <p>{{ record.uses }}</p>

                                <!-- URL -->
                                <p class="break-all">
                                    <a :href="record.redirect_url" target="_blank">
                                        {{ record.redirect_url}}
                                    </a>
                                </p>

                                <!-- Channel -->
                                <p>{{ record.channel_name }}</p>

                                <!-- Locale -->
                                <p>{{ record.locale }}</p>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$can('marketing.search_seo.search_terms.edit')">
    <a @click="selectedSitemap=1; editModal(record)">
                                            <span
                                                :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$can('marketing.search_seo.search_terms.delete')">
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
                                    {{ $t('admin::app.marketing.search-seo.search-terms.index.edit.title') }}
    </p>

                                <!-- Edit Modal title -->
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-else
                                >
                                    {{ $t('admin::app.marketing.search-seo.search-terms.index.create.title') }}
    </p>
                            </template><template #content>
                                <!-- ID -->
                                <FormControl type="hidden" name="id" />
                                <!-- Search Term -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.search-terms.index.create.search-query') }}
    </FormLabel>
                                    <FormControl type="text" name="term" rules="required" :label="$t('admin::app.marketing.search-seo.search-terms.index.create.search-query')" :placeholder="$t('admin::app.marketing.search-seo.search-terms.index.create.search-query')" />
                                    <FormError control-name="term" />
    </FormField>
                                <template v-if="selectedSitemap">
                                    <!-- Results -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.search-seo.search-terms.index.create.results') }}
    </FormLabel>
                                        <FormControl type="text" name="results" rules="required" :label="$t('admin::app.marketing.search-seo.search-terms.index.create.results')" :placeholder="$t('admin::app.marketing.search-seo.search-terms.index.create.results')" />
                                        <FormError control-name="results" />
    </FormField>
                                    <!-- Uses -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.search-seo.search-terms.index.create.uses') }}
    </FormLabel>
                                        <FormControl type="text" name="uses" rules="required" :label="$t('admin::app.marketing.search-seo.search-terms.index.create.uses')" :placeholder="$t('admin::app.marketing.search-seo.search-terms.index.create.uses')" />
                                        <FormError control-name="uses" />
    </FormField>
    </template>

                                <!-- Uses -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.search-seo.search-terms.index.create.redirect-url') }}
    </FormLabel>
                                    <FormControl type="text" name="redirect_url" :label="$t('admin::app.marketing.search-seo.search-terms.index.create.redirect-url')" :placeholder="$t('admin::app.marketing.search-seo.search-terms.index.create.redirect-url')" />
                                    <FormError control-name="redirect_url" />
    </FormField>
                                <!-- Channels -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.search-terms.index.create.channel') }}
    </FormLabel>
                                    <FormControl type="select" name="channel_id" rules="required" :label="$t('admin::app.marketing.search-seo.search-terms.index.create.channel')">
                                        <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <option
                                                :value="channel?.id"

                                            >
                                                {{ channel?.name }}
                                            </option>
                                        </template>
    </FormControl>
                                    <FormError control-name="channel_id" />
    </FormField>
                                <!-- Channels -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.search-terms.index.create.locale') }}
    </FormLabel>
                                    <FormControl type="select" name="locale" rules="required" :label="$t('admin::app.marketing.search-seo.search-terms.index.create.locale')">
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
                                 <Button button-type="submit" class="primary-button" :title="$t('admin::app.marketing.search-seo.search-terms.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
