<!-- `v-source-address`, ported from resources/views/admin/settings/inventory-sources/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $old, $props } from '@admin/runtime'

export default defineComponent({
    name: 'VSourceAddress',
    data() {
        return {
            country: `${($old('country') ?? $props().inventorySource?.country)}`,

            state: `${($old('state') ?? $props().inventorySource?.state)}`,

            countryStates: ($core.groupedStatesByCountries())                    }
    },

    methods: {
        haveStates() {
            if (this.countryStates[this.country] && this.countryStates[this.country].length) {
                return true;
            }

            return false;
        },
    }
})
</script>

<template>
                <!-- Source Address -->
                <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                    <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.settings.inventory-sources.edit.source-address') }}
    </p>

                    <!-- Country -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.edit.country') }}
    </FormLabel>
                        <FormControl type="select" id="country" name="country" rules="required" v-model="country" :label="$t('admin::app.settings.inventory-sources.edit.country')" :placeholder="$t('admin::app.settings.inventory-sources.edit.country')">
                            <template v-for="(country, idx1) in $values($core.countries())" :key="idx1">
    <option :value="country?.code">
                                    {{ country?.name }}
                                </option>
                            </template>
    </FormControl>
                        <FormError control-name="country" />
    </FormField>
                    <!-- State -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.edit.state') }}
    </FormLabel>
                        <template v-if="haveStates()">
                            <FormControl type="select" id="state" name="state" rules="required" v-model="state" :label="$t('admin::app.settings.inventory-sources.edit.state')" :placeholder="$t('admin::app.settings.inventory-sources.edit.state')">
                                <option
                                    v-for='(state, index) in countryStates[country]'
                                    :value="state.code"
                                >
                                    {{ state.default_name }}
                                </option>
                            </FormControl>
    </template>

                        <template v-else>
                            <FormControl type="text" id="state" name="state" rules="required" :value="($old('state') ?? $page.props.inventorySource?.code)" v-model="state" :label="$t('admin::app.settings.inventory-sources.edit.state')" :placeholder="$t('admin::app.settings.inventory-sources.edit.state')" />
    </template>

                        <FormError control-name="state" />
    </FormField>
                    <!-- City -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.edit.city') }}
    </FormLabel>
                        <FormControl type="text" id="city" name="city" rules="required" :value="($old('city') ?? $page.props.inventorySource?.city)" :label="$t('admin::app.settings.inventory-sources.edit.city')" :placeholder="$t('admin::app.settings.inventory-sources.edit.city')" />
                        <FormError control-name="city" />
    </FormField>
                    <!-- Street -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.edit.street') }}
    </FormLabel>
                        <FormControl type="text" name="street" id="street" rules="required" :value="($old('street') ?? $page.props.inventorySource?.street)" :label="$t('admin::app.settings.inventory-sources.edit.street')" :placeholder="$t('admin::app.settings.inventory-sources.edit.street')" />
                        <FormError control-name="street" />
    </FormField>
                    <!-- Post Code -->
                    <FormField class="mb-0!">
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.edit.postcode') }}
    </FormLabel>
                        <FormControl type="text" id="postcode" name="postcode" rules="required|postcode" :value="($old('postcode') ?? $page.props.inventorySource?.postcode)" :label="$t('admin::app.settings.inventory-sources.edit.postcode')" :placeholder="$t('admin::app.settings.inventory-sources.edit.postcode')" />
                        <FormError control-name="postcode" />
    </FormField>
    </div>
</template>
