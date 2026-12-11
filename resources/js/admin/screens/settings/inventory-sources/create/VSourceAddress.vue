<!-- `v-source-address`, ported from resources/views/admin/settings/inventory-sources/create.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $old } from '@admin/runtime'

export default defineComponent({
    name: 'VSourceAddress',
    data() {
        return {
            country: `${$old('country')}`,

            state: `${$old('state')}`,

            countryStates: ($core.groupedStatesByCountries())                    }
    },

    methods: {
        haveStates() {
            /*
            * The double negation operator is used to convert the value to a boolean.
            * It ensures that the final result is a boolean value,
            * true if the array has a length greater than 0, and otherwise false.
            */
            return !!this.countryStates[this.country]?.length;
        },
    }
})
</script>

<template>
                <!-- Source Address -->
                <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                    <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.settings.inventory-sources.create.address') }}
    </p>

                    <!-- Country -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.create.country') }}
    </FormLabel>
                        <FormControl type="select" id="country" name="country" rules="required" v-model="country" :label="$t('admin::app.settings.inventory-sources.create.country')" :placeholder="$t('admin::app.settings.inventory-sources.create.country')">
                            <option value="">
                                {{ $t('admin::app.settings.inventory-sources.create.select-country') }}
    </option>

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
                            {{ $t('admin::app.settings.inventory-sources.create.state') }}
    </FormLabel>
                        <template v-if="haveStates()">
                            <FormControl type="select" id="state" name="state" rules="required" :value="$old('state')" :label="$t('admin::app.settings.inventory-sources.create.state')" :placeholder="$t('admin::app.settings.inventory-sources.create.state')">
                                <option value="">
                                    {{ $t('admin::app.settings.inventory-sources.create.select-state') }}
    </option>

                                <option
                                    v-for='(state, index) in countryStates[country]'
                                    :value="state.code"
                                >
                                    {{ state.default_name }}
                                </option>
                            </FormControl>
    </template>

                        <template v-else>
                            <FormControl type="text" id="state" name="state" rules="required" :value="$old('state')" v-model="state" :label="$t('admin::app.settings.inventory-sources.create.state')" :placeholder="$t('admin::app.settings.inventory-sources.create.state')" />
    </template>

                        <FormError control-name="state" />
    </FormField>
                    <!-- City -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.create.city') }}
    </FormLabel>
                        <FormControl type="text" id="city" name="city" rules="required" :value="$old('city')" :label="$t('admin::app.settings.inventory-sources.create.city')" :placeholder="$t('admin::app.settings.inventory-sources.create.city')" />
                        <FormError control-name="city" />
    </FormField>
                    <!-- Street -->
                    <FormField>
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.create.street') }}
    </FormLabel>
                        <FormControl type="text" id="street" name="street" rules="required" :value="$old('street')" :label="$t('admin::app.settings.inventory-sources.create.street')" :placeholder="$t('admin::app.settings.inventory-sources.create.street')" />
                        <FormError control-name="street" />
    </FormField>
                    <!-- postcode -->
                    <FormField class="mb-0!">
                        <FormLabel class="required">
                            {{ $t('admin::app.settings.inventory-sources.create.postcode') }}
    </FormLabel>
                        <FormControl type="text" id="postcode" name="postcode" rules="required|postcode" :value="$old('postcode')" :label="$t('admin::app.settings.inventory-sources.create.postcode')" :placeholder="$t('admin::app.settings.inventory-sources.create.postcode')" />
                        <FormError control-name="postcode" />
    </FormField>
    </div>
</template>
